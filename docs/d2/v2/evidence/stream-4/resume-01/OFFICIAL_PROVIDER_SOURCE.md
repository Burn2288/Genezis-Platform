# Provider source note (not an archived page)

Checked2026-11-29 through public source lookup; no login/account/provider API invocation.

- [Current Telegram Login](https://core.telegram.org/bots/telegram-login): official library nonce support, signed ID tokens, server validation/JWKS, profile.id distinct from OIDC sub. Selected algorithm/client/origin/age policy and role/UOW design are GENEZIS engineering decisions, not quoted provider requirements.
- [Archived legacy widget](https://core.telegram.org/widgets/login-legacy): the displayed returned login fields and token-derived HMAC procedure do not document the added platform context nonce being provider-signed. Therefore WIP data is not reinterpreted as a nonce-bearing OIDC proof.
- [Mini Apps validation](https://core.telegram.org/bots/webapps#validating-data-received-via-the-mini-app) was consulted as an alternative and not selected for this pre-application-binding bootstrap. Existing BYOB path is preserved.

Only these retained facts/URLs/decision distinctions are evidence inputs. Full remote page bytes were not archived and no full-page hash is invented. This source note's exact bytes are hashed with the checked artifacts; future implementation must verify the configured provider actually meets the declared nonce/profile/algorithm/registration contract. Raw site examples/profile information are not copied to payload.
