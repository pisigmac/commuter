# Analytics

Commuter collects no telemetry and sends no usage data home. Local operators may derive counts and timings from audit events and daemon logs without changing the wire protocol.

Recommended local measurements: transaction duration, verification failure rate, abort rate, staged-effect count, dispatch latency, commit-failure rate, and recovery count. Do not export URIs, authorization headers, proxy tokens, or staged bodies.

Any future opt-in telemetry requires a separate explicit design, data minimization, and an off-by-default configuration.
