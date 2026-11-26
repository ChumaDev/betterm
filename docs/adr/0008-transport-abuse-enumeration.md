# ADR 0008: Transport, abuse control and enumeration resistance

Status: Proposed, 2026-11-26. Blocked: open high-severity inconsistencies remain; no protocol code until a human cryptographic review closes them. Amended 2026-11-26: the step-up actions and the routes that check them, the password change and recovery reset routes, the step-up timing of a password change and of a rotation, invite consumption, the registration modes and the verification flow, the hmac dependency, and the status of the code and of the tests.

## Context

The Betterm server accepts requests from anyone who can reach it. Four kinds of request need protection.

- Prelogin, login and recovery take an account identifier. If the responses differ for accounts that exist and accounts that do not, anyone can list the accounts on an instance. Registration has the same problem: a "name taken" response is an enumeration oracle.
- Login is a guessing target. A rate limit is needed, but a naive limit keyed only by the identifier lets an attacker lock a user out from anywhere. A limit keyed only by the source address is easy to evade with many addresses.
- A session token is a bearer credential (ADR 0005). Some actions change the password, the recovery authentication, the vault header or the account itself. A stolen session token must not be enough for them, so those actions need a fresh proof from the password (step-up, below).
- The server runs on the public internet for the hosted instance and on user hardware for self-hosting. Plain HTTP exposes the identifier, the OPAQUE messages and the session token to the network. Many self-hosted deployments sit behind a reverse proxy, so the server must see the real client address only when it is told which proxy to trust.

ADR 0005 (OPAQUE login, step-up) and ADR 0006 (recovery) define the messages and the step-up token. This ADR defines the transport, the rules for abuse, the server side of step-up, and the rules that keep responses uniform. The threat model lists the residual risks.

## Decision

### Transport

Status: Decided (ADR 0008), M2.

- The server speaks HTTPS. Plain HTTP is allowed only in the two cases below.
- The server binds to a loopback address (127.0.0.0/8 or ::1) with or without TLS. Plain HTTP on loopback is accepted without a warning.
- The server refuses to bind a non-loopback address unless TLS is configured. The override `BETTERM_ALLOW_INSECURE_HTTP=1` allows plain HTTP on a non-loopback address. With the override, the server logs a warning once at startup.
- TLS 1.2 is the minimum version. The server offers no legacy cipher suites. The certificate and key are provided in the server configuration. The key names and file formats are set in M2.
- When the server itself serves TLS, every response carries `Strict-Transport-Security: max-age=31536000`. The header does not include `includeSubDomains` or `preload`. A reverse proxy that terminates TLS must add the header itself, because the server cannot see that TLS is in use.
- The server sends no CORS headers. The clients are native code in `betterm-core`, and the web frontend calls the core through the Tauri bridge (ADR 0001). No browser page calls the server directly.
- Responses that carry OPAQUE messages, the recovery header, a session token or a step-up token are sent with `Cache-Control: no-store`.
- Status. The bind check and the warning for `BETTERM_ALLOW_INSECURE_HTTP=1` are Implemented (M0) in `betterm-server`. The server serves only `GET /v1/health` today (Implemented, M0). TLS and the other transport rules of this section are Planned (M2).

### Identifiers

Status: Decided (ADR 0008), M2.

- An identifier is the account login name the client submits. On the hosted instance it is an email address. The form on self-hosted instances is set in the server configuration.
- Before any lookup, the server normalizes the identifier: Unicode NFC, leading and trailing whitespace removed, and lowercase. All later steps use the normalized value.
- Identifiers travel in request bodies, never in URLs or query strings. Access logs therefore do not record them.
- Identifiers are never logged in plaintext. Where a log line needs to refer to an identifier, it uses the keyed hash from the next section.
- A malformed identifier is rejected by a format check before any lookup. The format check depends only on the string, so it reveals nothing about accounts. A malformed identifier gets one fixed response, which is different from the responses for well-formed identifiers.

### Keyed identifier hash

Status: Decided (ADR 0008), M2.

- `id_hash = HMAC-SHA256(server_key, normalized_identifier)`. Rate-limit counters and throttle records use this hash in place of the identifier.
- `server_key` is 32 random bytes from `getrandom`. It is generated at first start and kept in the data directory with owner-only file permissions. It is never sent to a client and never logged.
- An administrator can rotate the key. Rotation resets every counter and every throttle record.
- The keyed hash protects the counter storage. It does not protect the accounts table. The accounts table must hold identifiers to find accounts, so a database dump reveals them. This limit is stated in the threat model.

### Uniform responses for prelogin, login and recovery

Status: Decided (ADR 0008), M2. The timing bucket value is proposed and is measured in M2.

For each request, the response for a known identifier and the response for an unknown identifier are identical in:

- status code,
- headers,
- body shape and field names,
- timing bucket,

including when the request is throttled. A throttled response is a `429` with the same headers and the same body for known and unknown identifiers.

How this is achieved:

- **Prelogin and login.** For an unknown identifier, the server runs the OPAQUE protocol with no registration record. RFC 9807 defines the response for an unregistered credential identifier, and the server must use it. The server must not return early or branch on account existence before that step. The prelogin response carries no KDF parameters and no salt. The KDF parameters are compiled into the client (ADR 0005 and ADR 0009), so the server has nothing to return.
- **Step-up login.** The step-up login routes of ADR 0005 take an identifier and no session. They follow every rule of this section.
- **Recovery.** An unknown identifier and a wrong `RecoveryAuthKey` produce the same failure response. Only a correct `RecoveryAuthKey` for a known account returns the recovery-wrapped header.
- **Timing bucket.** Each of these responses is released at the next boundary of a fixed 100 ms grid, measured from request receipt. A response that takes longer than the bucket is not padded. The bucket must exceed the measured processing time of every path. The M2 test suite measures this (Planned, M2).
- **Response for a request that cannot succeed.** A request that cannot succeed (an unknown identifier, or a credential that does not match) gets the same response for known and unknown identifiers. A request with a correct credential for a known account may succeed. That difference is inherent and does not reveal whether an unknown identifier exists.

### Throttling of failed attempts

Status: Decided (ADR 0008), M2.

- Every identifier, existing or not, is covered by the same counter. The counter for a pair is created on its first failure. The lookup that runs before every response follows the same path whether or not the account exists.
- A failed attempt is a login, a step-up login or a recovery that does not complete: a wrong password, a failed OPAQUE finish, or a wrong `RecoveryAuthKey`. Prelogin alone is not a failure.
- The throttle record is keyed by `(client IP, id_hash)`. It is created on the first failure for that pair. It holds the consecutive failure count and the time until the next attempt is allowed.
- After `n` consecutive failures for a pair, the next attempt from that pair is refused until `min(2^(n-1) seconds, 900 seconds)` has passed since the last failure. A refused attempt returns `429` with `Retry-After`, the same way for known and unknown identifiers.
- A successful login or recovery clears the record for that pair.
- Throttling covers login, step-up login, prelogin and recovery for the pair. It does not cover registration, which has its own limits below.
- The server has no counter keyed by the identifier alone. A correct password is delayed only when the same client IP has failed recently for the same identifier. This is the one case where a valid login is refused, and it is limited to the source that failed. Online guessing cannot be limited without refusing some attempts, so this cost is accepted and documented.

### Client IP

Status: Decided (ADR 0008), M2.

- The client IP defaults to the socket peer address.
- `X-Forwarded-For` is read only when the socket peer address is in `trusted_proxies`, a CIDR list in the server configuration. The default list is empty.
- When the header is read, the server walks its entries from right to left and skips each address that is in `trusted_proxies`. The first address that is not trusted is the client IP.
- If every entry is trusted, or any entry is not a valid IP address, the header is ignored and the socket peer address is used.
- `Forwarded` (RFC 7239) and `X-Real-IP` are ignored.

### Registration

Status: Decided (ADR 0008), M2.

There are three registration modes. The mode is set in the server configuration. Closed is the default.

- **Closed mode (default).** The registration endpoints return a fixed `403 registration_disabled`, the same for every identifier and every request. No outgoing email is needed.
- **Invite mode.** Registration requires an invite code. Invite codes are 32 random bytes, stored as SHA-256 digests, single use, and valid for 7 days. An invite is consumed by any valid use of it, whether the identifier is taken or free. A valid use is a finish request that presents an unexpired, unused invite code with a well-formed identifier (Open details, item 8). An invalid invite code gets the same response whatever identifier is submitted. Invite mode needs no outgoing email and sends no verification email. A registration for a taken identifier gets the same response as one for a free identifier. It creates no account, but it still consumes the invite. The requester therefore learns that the identifier is taken only when login fails.
- **Open mode.** Anyone can register. Open mode requires outgoing email (SMTP) to be configured. The server refuses to start in open mode without it. Every open-mode account is verified by email.

Open mode in detail:

- **Hosted instance.** The hosted instance runs open mode with outgoing email. Registration requires a verified email address. An unverified registration creates no account. It is held as a pending record for 24 hours, and then it expires. Login, prelogin and recovery treat a pending record as an unknown identifier.
- **Verification email.** For a free identifier, the server sends a verification email with a single-use link. For a taken identifier, the server sends the existing account owner a notice and creates nothing. Both paths return the same response to the requester. Email is sent through a queue, so the two paths also take the same time.
- **Verification token.** The token is never in a query string or a request line. The email link opens a page of the instance with the token in the URL fragment. A fragment is not sent to the server. The page sends the token in the body of `POST /v1/accounts/verify`, and the server accepts the token only there (ARCHITECTURE.md, section 8, names the old GET form, which this ADR replaces).
- **Registration response.** The response for a taken and a free identifier is the same status, the same headers and the same body, in every mode that accepts registrations.

### Step-up enforcement

Status: Decided (ADR 0005, ADR 0008), M2.

The issue and lifetime rules of a step-up token are in ADR 0005 (Step-up authentication for sensitive actions). This section sets the actions, the routes that check them, and what the server enforces.

- **Actions.** A step-up token is bound to one action from this fixed list: `password_change`, `header_write`, `recovery_auth_change` and `account_delete`. It is also bound to one account. A token issued for one action cannot authorize another. It may be used by several requests of its action within its validity, and it is consumed by the final commit of that action.
- **Start and finish.** `POST /v1/account/step-up/start` takes the account identifier and one action from the list. An action outside the list is refused with `400`. `POST /v1/account/step-up/finish` completes the OPAQUE login for that identifier and returns a step-up token bound to that action and that account, valid for 5 minutes. A finish that succeeds returns the token and no session, and its response is sent with `Cache-Control: no-store`. Both routes take no session and follow the uniform response rules above.
- **Routes that check the token.** Each route in the table below needs the session of the account. The session check runs first, so a missing or invalid session gets `401`, as on every authenticated route. Each route checks that the token's action equals the action in its row, and it rejects any other action.

| Route | Action | Token consumed |
|---|---|---|
| `POST /v1/account/password/registration` | `password_change` | No. The uploaded registration is held with the token until the commit. |
| `PUT /v1/vault/header`, commit of a password change | `password_change` | Yes. Accepted only after the same token has completed the registration upload. |
| `PUT /v1/vault/header`, commit of a rotation (carries a new RecoveryAuthKey) | `recovery_auth_change` | Yes. |
| `PUT /v1/vault/header`, any other header write | `header_write` | Yes. |
| `DELETE /v1/account` | `account_delete` | Yes. |

- A request without a valid step-up token for its route's action gets `403 reauth_required`. The token may be missing, expired, already consumed, issued for another action or issued for another account. The response is the same for every one of these causes. The other codes for these routes follow ADR 0005 (Step-up): `412` for a stale `If-Match`, `409 registration_missing` for a missing or expired staged registration, and `400 invalid_write` for a contradictory header write.
- **Password change.** For a password change, the step-up login runs first. Its export key opens the current password wrap (ADR 0005), so the change needs it before the registration. The token then covers the registration upload and the commit, within its 5 minutes.
- A step-up token is consumed in the same transaction as the final commit of its action. A request that fails before that transaction commits, for example with `412`, does not consume the token. The client may then retry within the token's 5 minutes.
- **Rotation.** The client runs the step-up immediately before the header commit of a rotation, not at the start of the rotation (ADR 0007, Key epochs and rotation). A rotation that retries a rejected commit runs a new step-up before the retry.
- A password change and an account deletion revoke every session of the account, and they revoke the account's outstanding step-up tokens too.
- **Recovery reset (the one exception).** `POST /v1/account/recovery/reset/registration` and `POST /v1/account/recovery/reset` are authenticated by RecoveryAuthKey, take no step-up token, change the password slot and the OPAQUE registration, and revoke all sessions. This is the one exception to the step-up rule. Neither takes a session, because a user who lost the password cannot complete an OPAQUE login. The first route evaluates the new OPAQUE registration and holds it. The second checks RecoveryAuthKey, applies the registration, the new password wrap and the header, with `header_revision` increased by one, in one transaction. It issues no session. Both routes are throttled like the recovery endpoint (ADR 0006, Reset route).
- The 5-minute window replaces the earlier re-authentication window, which was based on the age of a session. The proof is now a token for one action.

### Global caps

Status: Decided (ADR 0008), M2.

- **Maximum accounts** (configuration). The check runs before any identifier is processed, and its response does not depend on the identifier. Pending registrations do not count.
- **Account creation attempts per source IP per day** (configuration). The check runs before any identifier is processed, and its response does not depend on the identifier.
- **Per-account quota** (ADR 0007).
- **General request rate limit per source IP.** This limit covers every unauthenticated endpoint and is keyed by the client IP alone. It is a guard against floods. It is not keyed by identifier, so it reveals nothing about accounts.

### Logging

Status: Decided (ADR 0008), M2.

- Access logs record the method, the path, the status code and the client IP. Request bodies and request headers are not logged.
- Identifiers are not logged in plaintext. A log line that refers to an identifier uses `id_hash`, and only at debug level.
- No log line records a secret, a session token, a step-up token, an OPAQUE message or a recovery value.

### Dependency: hmac (project rule 8)

Status: Decided (ADR 0008), M1 for betterm-crypto (the header MAC of ADR 0007) and M2 for betterm-server (the identifier hash of this ADR).

- **Why this crate.** The design needs HMAC-SHA256 in two places: the identifier hash of this ADR, and the header MAC of ADR 0007. The `hmac` crate of the RustCrypto MACs project is the generic HMAC implementation. The `hkdf` crate that the workspace already uses is built on it, and it takes the digest that `sha2` provides.
- **What it replaces.** No code in the tree. The alternatives are a hand-written HMAC, which project rule 1 forbids, and a plain SHA-256 over key and message, which is not a secure MAC because SHA-256 is vulnerable to length extension.
- **Version and maintenance.** `cargo info hmac` reports version 0.13.0 as the newest release in the crates.io index on 2026-11-26. The crate is licensed MIT OR Apache-2.0, which the allow list in `deny.toml` permits. Its minimum Rust version is 1.85, which matches the workspace. The source is the RustCrypto/MACs repository, maintained by the RustCrypto project.
- **Lock file.** `Cargo.lock` already contains `hmac` 0.13.0, as a dependency of `hkdf` 0.13.0, which `betterm-crypto` uses. Declaring it as a direct dependency adds no new version to the lock. A second version, 0.12.1, enters through `russh`. The change does not touch it.
- **Pin and feature.** The change adds `hmac = "0.13.0"` to `[workspace.dependencies]`, with the `zeroize` feature, so that MAC state is wiped on drop (ADR 0009). It confirms the version with `cargo info` before it pins it, as project rule 8 requires.
- **Project rules.** Project rule 1 already lists `hmac` among the allowed crates, so the change that adds it needs no edit to that list.
- **Verification.** The change runs `cargo fmt --all`, `cargo clippy`, `cargo test` and the dependency-rule check, as project rule 7 requires. Every cargo command that accepts `--locked` is run with it, and `cargo fmt` does not accept it. It also runs `cargo deny check`. The CI job that runs these checks is Planned until its first green run.

### Residual risks

Status: Decided (ADR 0008), M2. These risks are stated in the threat model. This ADR does not remove them.

- **Distributed online guessing.** An attacker with many source addresses is limited only by the per-source delay and the server's cost per attempt. Password strength and the client-side Argon2id cost are the main defenses.
- **Denial of service.** Each request costs server work. A flood from many sources can exhaust CPU or database capacity. The general per-IP limit reduces the risk from one source only.
- **Counter growth.** Throttle records for many identifiers accumulate. Records that have had no failure for 24 hours are removed.
- **Trusted-proxy misconfiguration.** A trusted list that is too broad lets clients spoof their address. A list that is too narrow puts all clients behind a proxy in one bucket, which makes the per-IP caps global.
- **Email abuse.** A stranger can request verification for an address that is not theirs. The per-IP cap and the pending-record expiry bound this.
- **Timing.** The timing bucket reduces the timing signal. It does not remove it. The bucket is a measured property, not a proof.
- **Password phishing.** A step-up token needs the password. An attacker who has a phished password can obtain a step-up token for one action within 5 minutes, as with any password use. The step-up rule stops a stolen session token alone. It does not stop a stolen password.

## Consequences

- A self-hosted instance cannot start on a non-loopback address without TLS or the explicit override. A Docker image bound to all interfaces inside the container falls under this rule. The image documentation (M2) must show two setups: TLS in the container, and a reverse proxy with TLS. The override is for lab use.
- A reverse proxy on the same host can bind the server to loopback. Then no override is needed, and the proxy is the only public listener.
- With a reverse proxy on another host, the operator must set `trusted_proxies` to that proxy's address. Without it, every client appears to come from the proxy, and the per-IP caps apply to all users together.
- Open mode cannot start without outgoing email. Closed mode and invite mode run without it.
- A legitimate user on the same IP as an attacker can be delayed after failed attempts. The delay lasts at most 15 minutes per pair. The delay ends by itself. No request shortens it.
- Registration gives the same response for taken and free identifiers. A person who types an address learns nothing from the registration response. The owner of an address learns from the email received: a verification link, or a notice that an account already exists. In invite mode, a taken identifier is revealed only when login fails.
- Step-up adds one login to each header write, each password change, each recovery-authentication change and each account deletion. A stolen session token cannot write the vault header, change the password or the recovery authentication, or delete the account. A token of one action cannot perform another action. A failed action leaves its step-up token usable for the rest of its 5 minutes.
- Uniform responses and timing buckets are Planned (M2) as tests, and they are not provable. The M2 test suite will measure the response shape, the status and the timing distribution for known and unknown identifiers. Once it exists, a change to any endpoint must keep those tests passing.
- The keyed hash keeps counter tables free of plaintext identifiers. It does not keep the accounts table free of them, so a database dump still discloses account identifiers.

## Open details

1. Numeric values. Proposed: timing bucket 100 ms; delay base 1 second; delay cap 900 seconds; failure counter reset after 24 hours without a failure; pending registration expiry 24 hours; verification link valid 24 hours; invite validity 7 days. Decided: the step-up token is valid for 5 minutes (ADR 0005). The proposed values are checked against measurements in M2.
2. Identifier normalization is NFC, trim, lowercase. Lowercasing is a choice. It matches common practice for email addresses on the hosted instance. Self-hosted operators who need case-sensitive identifiers must say so in the configuration (M2).
3. The HMAC dependency. Resolved: see "Dependency: hmac" above.
4. Server key location and format: a 32-byte file in the data directory, owner-only permissions. Environment-variable input is not supported. A variable is visible to other processes of the same user. A file with owner-only permissions is not.
5. Default numbers for the caps: proposed, no account cap on self-hosted and 5 account creation attempts per source IP per day on the hosted instance. Both are set in configuration.
6. The general per-IP request rate limit: its numbers are set in configuration and are not part of the enumeration rules.
7. Open mode without outgoing email. Resolved: open mode requires outgoing email, and the server refuses to start without it (Registration). No account is created in open mode without verification.
8. Invite consumption. Decided: an invite is consumed by any valid use, whether the identifier is taken or free (Registration). The code is presented in the finish request, `POST /v1/accounts/finish`. The start request neither checks nor consumes it. A valid use needs an unexpired, unused code and a well-formed identifier. A registration for a taken identifier consumes the invite and creates no account. Invite mode keeps no pending record, so no invite is held while a registration is in progress.
9. Notice email to an existing owner: sent at most once per identifier per 24 hours, so the notice cannot be used to flood an owner.
10. The set of endpoints that send `Cache-Control: no-store` is confirmed in M2. The rule covers responses that carry OPAQUE messages, recovery values, session tokens and step-up tokens.
11. Startup warning: the server logs a warning at startup when `trusted_proxies` is empty and the server binds to a non-loopback address. This flags a likely reverse-proxy misconfiguration.
12. Config key names, the invite-code format and the exact response bodies are set in M2. The shape rules in this ADR apply to them.
13. Verification page. The email link opens a page of the instance. The page reads the token from the URL fragment and sends it in the body of `POST /v1/accounts/verify`. Whether the server or a static site hosts the page, and its route, are set in M2. The fragment is not sent to the server, so the token appears in no request line and no access log.
14. Step-up token transport. The proposed name of the request header is `Step-Up-Token`. The name is set in M2. The token never travels in a URL or a query string.
15. **Route for a recovery-authentication change.** Decided: there is no route of its own. The RecoveryAuthKey verifier changes only in the rotation commit, `PUT /v1/vault/header` under `recovery_auth_change`, which stores the new verifier in the same transaction as the header (ADR 0006, Recovery authentication).
16. The threat model and the architecture document are updated in the same change that implements this ADR, as project rule 6 requires. Status labels for each control (Implemented, Decided, or Planned) follow the convention in ARCHITECTURE.md.
17. **Password change requests.** Decided here, the least surprising option. An action outside the list of Step-up enforcement is refused with `400`. The registration that `POST /v1/account/password/registration` uploads is held with the step-up token, and only the commit applies it. The commit of a password change is refused with `409 registration_missing` unless that upload completed under the same token. A held registration is discarded when its token expires. The exact field names are set in M2 (item 14).
18. **Recovery reset requests.** Decided here, the least surprising option. The registration that `POST /v1/account/recovery/reset/registration` uploads is held for 5 minutes, the same as a step-up token, and it is discarded when the reset commit succeeds or the time passes. Both routes are throttled like the recovery endpoint (ADR 0006, Reset route), so the held state cannot be filled without limit. Planned (M2).
