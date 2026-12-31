# RunApart in the Microsoft Store

For the owner. The Store is the free way to an installation without a warning: Microsoft signs the package. It is an edition of its own beside the installer and the zip.

## Once

1. Open a developer account at [storedeveloper.microsoft.com](https://storedeveloper.microsoft.com). It is free. A company account shows the company as the publisher; the type cannot be changed later. One account holds all apps.
2. In Partner Center choose **Apps and games, New product, MSIX or PWA app** and reserve the name **RunApart**.
3. Under **Product identity** are two values: **Package/Identity/Name** and **Package/Identity/Publisher**. Put them into GitHub, **Settings, Secrets and variables, Actions, Variables**, as `RUNAPART_STORE_NAME` and `RUNAPART_STORE_PUBLISHER`. They are not secret.

## Each version

1. `cargo run -p runapart-tools -- package windows program`, then `cargo run -p runapart-tools -- package store`, on Windows with the Windows SDK. The package is `dist/store/RunApart-…-store.msix`. It needs no certificate.
2. Upload it in Partner Center and send it in. Microsoft looks at it before it appears.

They ask why the package needs `runFullTrust`: RunApart is a normal desktop program that starts other desktop programs with a folder of their own.

The Store takes no version that begins with 0, so 0.7.0 is 1.0.700.0 there.

## What is different in this edition

- The Store updates it. RunApart does not look for new versions itself
- Its list and its copies are in `%USERPROFILE%\.runapart-store`. It does not see the profiles of the other edition. Windows would delete a list in AppData together with the app, and the logins would then belong to nobody
- A package may not take links over by itself. For apps that sign in through the browser, RunApart shows a button to the Windows settings. Choose RunApart there once for the links of that app
- It cannot open by itself when you sign in to Windows
