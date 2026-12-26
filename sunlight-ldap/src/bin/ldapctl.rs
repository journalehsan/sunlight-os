use rpassword::prompt_password;
use std::{env, path::PathBuf, process};
use sunlight_ldap::{
    config_permissions, load_config, Config, KvSecretStore, LdapProvider, SecretStore,
    DEFAULT_CONFIG, SECRET_REF,
};

fn config_path() -> PathBuf {
    env::var_os("SUNLIGHT_LDAP_CONFIG")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_CONFIG))
}
fn read_config() -> Config {
    let path = config_path();
    match load_config(&path) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("ldapctl: {error}");
            process::exit(1);
        }
    }
}
fn usage() {
    eprintln!("Usage: ldapctl [--config PATH] <config-check|provision-service-account|test-connection|authenticate USER>");
}

fn main() {
    let mut args = env::args().skip(1).collect::<Vec<_>>();
    let mut path = None;
    if args.first().map(String::as_str) == Some("--config") {
        if args.len() < 2 {
            usage();
            process::exit(2);
        }
        path = Some(PathBuf::from(args.remove(1)));
        args.remove(0);
    }
    if let Some(path) = path {
        env::set_var("SUNLIGHT_LDAP_CONFIG", path);
    }
    match args.first().map(String::as_str) {
        Some("config-check") if args.len() == 1 => {
            let path = config_path();
            let config = read_config();
            if let Err(error) = config_permissions(&path) {
                eprintln!("ldapctl: {error}");
                process::exit(1);
            }
            println!("configuration valid: {}", path.display());
            println!("provider: {}", config.ldap.provider);
            println!(
                "server: {}:{} (timeout {}s)",
                config.server.host, config.server.port, config.server.timeout
            );
            println!("TLS: LDAPS with hostname and certificate verification enabled");
            println!("secret reference: {}", config.bind.credential_ref);
        }
        Some("provision-service-account") if args.len() == 1 => {
            let config = read_config();
            let first = prompt_password("LDAP service-account password: ").unwrap_or_else(|e| {
                eprintln!("ldapctl: cannot read password: {e}");
                process::exit(1);
            });
            let second =
                prompt_password("Repeat LDAP service-account password: ").unwrap_or_else(|e| {
                    eprintln!("ldapctl: cannot read password: {e}");
                    process::exit(1);
                });
            if first != second {
                eprintln!("ldapctl: passwords do not match");
                process::exit(1);
            }
            if first.is_empty() {
                eprintln!("ldapctl: password must not be empty");
                process::exit(1);
            }
            if let Err(error) = KvSecretStore::default().put(&config.bind.credential_ref, &first) {
                eprintln!("ldapctl: {error}");
                process::exit(1);
            }
            println!(
                "service-account credential stored in Secret Manager ({})",
                SECRET_REF
            );
        }
        Some("test-connection") if args.len() == 1 => {
            let config = read_config();
            let provider = match LdapProvider::new(config, KvSecretStore::default()) {
                Ok(provider) => provider,
                Err(error) => {
                    eprintln!("configuration: FAIL ({error})");
                    process::exit(1);
                }
            };
            println!("DNS/TCP/TLS: connecting to configured LDAPS endpoint with certificate and hostname validation...");
            match provider.test_connection() {
                Ok(()) => {
                    println!("DNS: PASS");
                    println!("TCP: PASS");
                    println!("TLS certificate and hostname: PASS");
                    println!("service-account bind: PASS");
                    println!("user search capability: PASS");
                }
                Err(error) => {
                    println!("connection/authentication: FAIL ({error})");
                    process::exit(1);
                }
            }
        }
        Some("authenticate") if args.len() == 2 => {
            let username = &args[1];
            let password = prompt_password("LDAP user password: ").unwrap_or_else(|e| {
                eprintln!("ldapctl: cannot read password: {e}");
                process::exit(1);
            });
            let provider = match LdapProvider::new(read_config(), KvSecretStore::default()) {
                Ok(provider) => provider,
                Err(error) => {
                    eprintln!("ldapctl: {error}");
                    process::exit(1);
                }
            };
            match provider.authenticate(username, &password) {
                Ok(_) => println!("authentication: PASS"),
                Err(sunlight_ldap::Error::InvalidCredentials) => {
                    println!("authentication: FAIL (invalid credentials)");
                    process::exit(1);
                }
                Err(sunlight_ldap::Error::UserNotFound) => {
                    println!("authentication: FAIL (user not found)");
                    process::exit(1);
                }
                Err(error) => {
                    println!("authentication: FAIL ({error})");
                    process::exit(1);
                }
            }
        }
        _ => {
            usage();
            process::exit(2);
        }
    }
}
