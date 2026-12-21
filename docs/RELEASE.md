# Shipping KaleiDiskScope

Use a reviewed, clean checkout of the current main commit on the signing Mac. The commands below run from the repository root. Keep the app version identical in both Cargo manifests and `ios/Configuration.xcconfig`. Increment `CURRENT_PROJECT_VERSION` there for each new Apple build. Run `cargo test --workspace --release --locked` and `node --test packaging/availability.test.mjs` before signing.

The public CI builds are for testing. A push, pull request or tag cannot run the signing commands below. GitHub Actions has no Apple secrets or publishing token. Local packages, build logs and verification receipts stay in the ignored `dist/releases/<commit>/` directory. Never attach the whole folder to a release.

## Signing Mac

Use Xcode, Node 22 or newer, Python 3, GitHub CLI and Rust stable. Install the iOS and both Mac Rust targets.

```sh
rustup target add aarch64-apple-ios aarch64-apple-darwin x86_64-apple-darwin
```

The configured Mac uses the team's existing release Keychain item. On another authorized signing Mac, put the Apple team setting in the ignored `ios/Local.xcconfig` and the name of the Keychain service in the ignored `packaging/local.json` as `{"keychainService":"SERVICE_NAME"}`. The generic password under account `release-cli` contains base64 JSON with keyId, issuerId and privateKey for a team API key authorized for automatic provisioning and cloud signing. The scripts use a private temporary file for Apple command-line tools. Keep private keys out of the checkout. Direct distribution also requires a matching Developer ID Application identity in the login Keychain.

## App Store and TestFlight

Use [one app record](https://developer.apple.com/help/app-store-connect/create-an-app-record/add-a-new-app/) for iOS and macOS with the registered identifier `com.greymansoftware.kaleidiskscope`. Choose manual release for both platforms. In Pricing and Availability, turn off automatic availability for new regions and select the 147 approved storefronts listed in [availability.mjs](../packaging/availability.mjs).

The current policy excludes the EU 27 pending [DSA trader verification](https://developer.apple.com/help/app-store-connect/manage-compliance-information/manage-european-union-digital-services-act-trader-requirements/). Mainland China has an independent hold. Keep both sets unavailable, with no preorders or scheduled rollout. After verified clearance, review the policy and tests in a separate change, update the selected storefronts and rerun the check. An address update alone never changes this policy.

```sh
node packaging/release.mjs store
node packaging/release.mjs regions
node packaging/release.mjs validate ios
node packaging/release.mjs validate mac
```

The first command exports both packages locally. The Mac build uses App Sandbox and user-selected read/write access. Check the file picker, Finder reveal, Trash and pairing on a clean Mac. Check iPhone, Duo and iPad layouts on devices or simulators.

Only when authorized to deliver the build, run the following one platform at a time. These commands validate and upload to App Store Connect for processing. They do not invite testers, submit for review or release publicly.

```sh
node packaging/release.mjs upload ios
node packaging/release.mjs upload mac
```

Check processing and compliance in App Store Connect before assigning TestFlight groups. Refresh the [screenshots, preview videos and listing](../packaging/store/README.md) for each release. Complete privacy declarations, export compliance and review notes there. Rerun `regions` before submitting for review and immediately before and after manual release. The script reads the live settings and blocks delivery on mismatches. It cannot prevent an operator changing settings or publishing directly in Apple's console.

## GitHub Releases

Run **Desktop release candidates** from main. With Windows signing off this tests installer compilation and creates a Linux archive with GitHub provenance. Rehearsal installers are unsigned and cannot be used by the draft command.

Production Windows signing uses [Azure Artifact Signing](https://github.com/Azure/artifact-signing-action) with a public trust certificate profile. Federate an Entra application to GitHub Actions for the subject `repo:GreyManSoftware/KaleiDiskScope:environment:windows-signing` and audience `api://AzureADTokenExchange`. Grant the certificate profile signer role only on that profile. Configure the protected [windows-signing environment](https://github.com/GreyManSoftware/KaleiDiskScope/settings/environments) with these variables.

| Variables | Value |
| --- | --- |
| AZURE_CLIENT_ID, AZURE_TENANT_ID, AZURE_SUBSCRIPTION_ID | Federated application's client, tenant and subscription identifiers |
| SIGNING_ENDPOINT, SIGNING_ACCOUNT, SIGNING_PROFILE | Regional endpoint URL, signing account and profile names |
| WINDOWS_PUBLISHER | Exact expected Authenticode certificate subject |

Use the personal repository account for the GitHub CLI. Review the exact commit before approving a production job. Both executable and installer signatures must pass publisher and timestamp checks.

```sh
gh workflow run release.yml --ref main -f sign_windows=true
node packaging/release.mjs notarize
node packaging/release.mjs draft RUN_ID
```

Use the numeric Actions run ID from the run URL. To test Developer ID signing locally without submitting to Apple's notary service use `sign` in place of `notarize`. The draft requires a stapled universal Mac zip, a signed Windows installer, a Linux archive and the same commit on main. It checks GitHub attestations for both hosted artifacts and includes SHA256SUMS. Review notes, hashes and clean-machine smoke tests before publishing the draft. GitHub downloads are public worldwide when published. Storefront restrictions only apply to Apple distribution.
