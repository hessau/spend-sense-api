# GET /v1/me/profile

Last verified: 2026-09-29

Returns the authenticated user's local profile state. Requires `Authorization: Bearer <token>` and has no request body. See the [sign-in and onboarding flow](../../flows/sign-in-and-profile.md) for token validation and identity lookup.

An authenticated first valid GET provisions the user and returns `200` with `data = {state:"needs_profile", user:{id,email,username:null,first_name:null,last_name:null}, missing_fields:["username","first_name","last_name"]}`. A known complete user returns `state:"complete"` and an empty `missing_fields` array. Partly complete users receive only their missing field names. No email suggestion or redirect is returned. These shapes come from the [handler and response test](../../../../crates/spendsense-http/src/profile.rs); the [middleware](../../../../crates/spendsense-http/src/auth.rs) performs provisioning.

Missing, malformed, or invalid Bearer tokens and inactive identities return 401. For an unknown identity, unavailable UserInfo returns 503; mismatched UserInfo subject returns 401; missing or invalid email returns `502 provider_profile_incomplete`; duplicate email returns `409 email_conflict`. Database failures return 500. Errors use the shared [API envelope](../../../../crates/spendsense-http/src/error.rs), and [request middleware](../../../../crates/spendsense-http/src/lib.rs) adds `x-request-id`. Existing users do not trigger a UserInfo fetch. An Auth0 browser round trip has not been run in this workspace.
