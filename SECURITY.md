# Security

## Report a vulnerability

Use the repository's private vulnerability reporting flow in the GitHub Security tab when it is available. If it is unavailable, contact the project owner privately and request a secure reporting channel. Include the affected commit or release, Windows version, privileges required, impact, and the minimum reproduction details needed to investigate. Redact process arguments, account names, machine identifiers, credentials, and other sensitive data.

Coordinate disclosure with the owner before posting details or reproductions in public issues, comments, or commits.

## Security scope

The development branch contains a local monitor and a user-initiated executable launcher. The supported Windows builds and releases will be documented as release artifacts become available.

TuskManager runs using the privileges granted by Windows. Collect only the data needed for visible metrics, keep process data local, and handle denied or unavailable information explicitly. Future changes that can mutate system state must validate the target identity and request only the Windows access rights needed for that action. Operations with sensitive results, such as process dumps, require an explicit user action and appropriate filesystem handling.

Run new task uses the current process token, including when TuskManager is elevated. The dialog displays the privilege level when Windows reports it. The launcher passes the selected executable explicitly to Windows, with arguments supplied by the user. It retains neither executable paths nor arguments in saved preferences.

Report dependency issues, mishandling of sensitive data, incorrect authorization, unsafe privileged behavior, or paths that can act on the wrong target. Remote monitoring is planned and requires a separate design and security review.
