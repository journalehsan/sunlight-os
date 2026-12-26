# LDAP Team Request — SunlightOS LDAPS Integration

**Date:** December 26, 2026
**Request:** Verify network access and service-account LDAPS binding for the SunlightOS development environment.

## Confirmed client configuration

- Service-account bind name: `svc-201110@mtnirancell.ir`
- Short bind name `svc-201110` is not used; the UPN form was confirmed as required by the previous PHP integration.
- User search base: `OU=Users,OU=MTN Irancell Accounts,DC=mtnirancell,DC=ir`
- User attribute: `sAMAccountName`
- Required secure port: TCP `636`
- TLS verification remains enabled; no certificate-validation bypass is permitted.

## Endpoints supplied by LDAP team

| Hostname | Address | Port | Client result |
|---|---|---:|---|
| `twldap.mtnirancell.ir` | `10.224.233.11` | 636 | DNS resolves; TCP/LDAPS timed out |
| `teldap.mtnirancell.ir` | `10.133.91.51` | 636 | DNS resolves; TCP/LDAPS timed out |

TCP port `389` was also tested against both addresses and timed out. No TLS handshake or LDAP bind was reached. The client has a route through gateway `10.133.32.1` from source address `10.133.32.102`.

## Certificate material

The development machine has the following files in the supplied certificate directory:

- `MTNIrancell CA.cer` — self-signed organizational CA certificate.
- `MTNISubCA01.cer` — intermediate CA issued by `MTNIrancell CA`.
- `mtnirancell_ir_wildcard.pfx` — PKCS#12 bundle containing server/private-key material; it is not used as a trust anchor.

The client references the two CA certificates without copying or modifying them.

## Requested LDAP-team checks

Please verify the following for source `10.133.32.102`:

1. Firewall and routing allow TCP `636` to at least one of the two LDAP hosts.
2. The LDAP listener is active and accepts LDAPS connections from this source network.
3. The server certificate chain is valid for the hostname clients should use, including the required SAN entry.
4. The service account `svc-201110@mtnirancell.ir` is enabled and permitted to perform the configured user search.
5. The expected bind is simple bind using the UPN above, over LDAPS.
6. The user search base and `sAMAccountName` attribute are correct for this account.
7. If access requires a different source address, VIP, hostname, or port, please provide that exact value.

Please do not send the service-account password by email. The client will provision it interactively into the protected Secret Manager after connectivity is confirmed.

## Current SunlightOS status

The provider, configuration validation, protected credential reference, CA loading, hostname verification, service bind, escaped user lookup, and user-password bind code are implemented. Real bind and authentication qualification are blocked only by the observed network timeout; no successful LDAP authentication is being claimed.

Once an endpoint is reachable, the next checks are:

```text
ldapctl config-check
ldapctl provision-service-account
ldapctl test-connection
ldapctl authenticate <sAMAccountName>
```
