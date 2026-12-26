# SUNLIGHT-LDAP-01

This milestone adds the host-side `sunlight-ldap` provider and `ldapctl` utility. It reuses the existing `sunlight-kv` Secret Manager vault namespace for `secret://ldap/service-account`; the password is never represented in the TOML configuration, command arguments, or output. The existing `sunlight-account-broker` remains OAuth-only and unconfigured, so LDAP protocol handling is kept in a separate provider boundary.

The development certificate directory contains `MTNIrancell CA.cer` (self-signed CA), `MTNISubCA01.cer` (intermediate CA issued by that CA), and `mtnirancell_ir_wildcard.pfx` (PKCS#12 bundle containing a server certificate/private key and therefore not used as a trust anchor). The `.pfx` password and private-key material are intentionally not read or reported. The two PEM CA files remain in their original location and are referenced by `ca_certificates`.

Use `ldapctl --config /etc/sunlight/identity/ldap.conf config-check`, `provision-service-account`, `test-connection`, and `authenticate USER`. `test-connection` and `authenticate` require a reachable `sunlight-kv` socket and a provisioned vault entry. No UAC, kernel account-session, group synchronization, domain join, or local-login path is changed by this milestone.

The service bind username is configured as the Active Directory UPN `svc-201110@mtnirancell.ir`. The earlier short-name form `svc-201110` is not used because the organizational LDAP integration confirmed that the UPN form is required.

See [the LDAP-team request](sunlight-ldap-01-ldap-team-request.md) for the observed endpoint timeouts and the exact connectivity and bind checks requested from the directory team.
