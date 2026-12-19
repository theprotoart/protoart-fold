# Privacy

ProtoArt Fold runs entirely on your Mac. Your pictures, folders and settings never leave it.
There is no account, no telemetry, no analytics and no crash reporting.

## When the app goes online

| Where | When | What is sent |
| --- | --- | --- |
| api.github.com, github.com | Only if you said yes to "check for updates once a day", or you press Settings → Updates → Check now; downloading an update when you press Download | A request for this project's latest release; the installer, its checksum and its signature. Nothing about you or this Mac. |

The ♥ support buttons open Buy Me a Coffee or PayPal in your own browser; the app itself sends nothing.

## What is stored on your Mac

| Location | Contents |
| --- | --- |
| `~/Library/Application Support/com.protoart.fold/library.json` | Your artwork list, favourites, the folders and apps you were restyling, and the update setting |
| `~/Library/Application Support/com.protoart.fold/images/` | Copies of the pictures you added (PNG, at most 1600 px) |
| `~/Library/Application Support/com.protoart.fold/updates/` | A downloaded update, until it's installed |

Custom icons are stored by macOS inside each folder or app you restyled (a hidden `Icon` file). **Restore original
icon** removes it. Deleting the app's folder above removes everything else.
