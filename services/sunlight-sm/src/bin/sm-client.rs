#![cfg(feature = "host")]

use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;

use sunlight_sm::host::{Client, Request, Response};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let socket = PathBuf::from(std::env::var("SUNLIGHT_SM_SOCKET")?);
    let command = args
        .next()
        .ok_or("usage: sm-client <init|unlock|lock|status|put|get|delete> ...")?;
    let mut client = Client::connect(socket)?;
    let response = match command.as_str() {
        "init" => {
            let wallet = args.next().ok_or("wallet required")?;
            Request::Initialize {
                wallet,
                passphrase: prompt_secret("Passphrase: ")?,
            }
        }
        "unlock" => {
            let wallet = args.next().ok_or("wallet required")?;
            Request::Unlock {
                wallet,
                passphrase: prompt_secret("Passphrase: ")?,
            }
        }
        "lock" => Request::Lock {
            wallet: args.next().ok_or("wallet required")?,
        },
        "status" => Request::Status {
            wallet: args.next().ok_or("wallet required")?,
        },
        "put" => {
            let wallet = args.next().ok_or("wallet required")?;
            let entry = args.next().ok_or("entry required")?;
            let revision = args.next().ok_or("expected revision required")?.parse()?;
            let username = prompt_secret("Username (hidden): ")?;
            let secret = prompt_secret("Secret (hidden): ")?;
            Request::Put {
                wallet,
                entry,
                username,
                secret,
                expected_revision: revision,
            }
        }
        "get" => Request::Get {
            wallet: args.next().ok_or("wallet required")?,
            entry: args.next().ok_or("entry required")?,
        },
        "delete" => {
            let wallet = args.next().ok_or("wallet required")?;
            let entry = args.next().ok_or("entry required")?;
            let revision = args.next().ok_or("expected revision required")?.parse()?;
            Request::Delete {
                wallet,
                entry,
                expected_revision: revision,
            }
        }
        _ => return Err("unknown command".into()),
    };
    let response = client.request(response)?;
    match response {
        Response::Entry {
            username,
            secret,
            revision,
        } => {
            eprintln!(
                "entry received: username_bytes={} secret_bytes={} revision={}",
                username.len(),
                secret.len(),
                revision
            );
        }
        other => println!("{other:?}"),
    }
    Ok(())
}

fn prompt_secret(prompt: &str) -> io::Result<Vec<u8>> {
    let stdin = io::stdin();
    if !stdin.is_terminal() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "secret input requires a terminal",
        ));
    }
    eprint!("{prompt}");
    io::stderr().flush()?;
    let fd = 0;
    let mut term = unsafe { std::mem::zeroed::<libc::termios>() };
    if unsafe { libc::tcgetattr(fd, &mut term) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let original = term;
    term.c_lflag &= !libc::ECHO;
    if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &term) } != 0 {
        return Err(io::Error::last_os_error());
    }
    let mut input = String::new();
    let result = io::stdin().read_line(&mut input);
    let _ = unsafe { libc::tcsetattr(fd, libc::TCSANOW, &original) };
    eprintln!();
    result?;
    let mut bytes = input.trim_end_matches(['\r', '\n']).as_bytes().to_vec();
    input.clear();
    Ok(std::mem::take(&mut bytes))
}
