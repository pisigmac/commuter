# Email operations

Commuter sends no email and includes no SMTP credentials or templates. An agent attempting SMTP is outside the supported HTTP broker. An HTTP-based email API mutation can be staged, but after commit delivery cannot be recalled. Use downstream idempotency, test recipients, and separate approval for high-impact messages.
