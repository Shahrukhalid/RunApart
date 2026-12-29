# Security

Please report a security problem privately: on this repository, open **Security** and choose **Report a vulnerability**, or write to info@nexonictechnologies.com. Please do not open a public issue for it.

## What RunApart protects, and what it does not

RunApart keeps accounts from getting mixed up. It is not a security barrier. Every profile belongs to your user account on the computer, so any program you run can read it. For strict separation between clients, use separate user accounts or computers.

RunApart does not:

- read, copy or change passwords, cookies or sign-in tokens
- change, copy or re-sign installed apps
- ask for administrator rights, install services, or change which app opens links
- close or end programs by name
- send anything over the network

## Checks before something opens

- The app's signature must belong to the expected maker. A look-alike is refused.
- Only recipes built into RunApart can start a program. Catalog entries cannot.
- Every value is passed as one separate argument. No shell is involved, except in the small shortcut apps on macOS, which contain one fixed command and a profile number.
- Profile folders get random names and are checked to be real folders inside RunApart's own area. Links are refused.
- API keys and other profiles' folder settings are removed from the environment of what is started.
- If it is unclear whether a profile is in use, nothing is started, archived or removed.

The browser check runs a page on your own computer for a few minutes at most, under a random address, and refuses requests from anywhere else.
