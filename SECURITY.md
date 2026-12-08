# Security policy

The latest published stable version is supported. Older versions do not receive separate security backports.

Use [GitHub private vulnerability reporting](https://github.com/HaHaHaunT/SwiftCrosshair/security/advisories/new) if available. Otherwise open an issue requesting a private contact without publishing exploit details or credentials. No response-time guarantee is made.

Include version, Windows version, impact and minimal reproduction. Do not test other users' systems or post tokens, personal configurations or account information.

The app uses ordinary Windows overlay/window APIs, not injection/drivers. Optional release checks use system-validated HTTPS and are off by default. This version only opens the download page; it never executes downloaded code or replaces itself. Imported profiles are data with integrity checks and size limits.

No publisher certificate is currently configured. SHA-256 detects corruption but does not protect against a compromised publisher account. Do not disable Defender/SmartScreen. Future signing must use a real certificate outside source control; no test/fake signature is shipped.
