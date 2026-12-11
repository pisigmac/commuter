# Staging

Use a separate OS user, `COMMUTER_HOME`, temporary workspace parent, and loopback upstream. Never point a staging transaction at production API credentials merely to test commit.

Release rehearsal: start service, create and abort a transaction, reject an unverified commit, pass verification, stage a POST against a loopback recorder, commit, verify one dispatch, stop and restart the daemon, validate the audit chain, and test backup recovery. The automated release checks provide portable coverage; namespace and crash-fault tests are required before a production security claim.
