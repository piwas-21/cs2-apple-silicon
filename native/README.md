# CS2Kit Check

Read-only developer preview for Apple Silicon. Build from the repository root with
the Rust compiler, Xcode command line tools and the macOS SDK installed.

```bash
./native/build.sh
```

Open the app at the printed path. Each build uses a fresh directory in dist.
The app includes its Rust helper, uses SwiftUI and Metal, and reads only local
system information. The helper emits a versioned JSON result. It checks the
home volume, looks for a Rosetta runtime file and reads OS and CPU information.
It does not run an Intel program, modify a bottle or make a network request.
Disk thresholds are planning estimates from the existing setup flow. A green
row does not certify game support. The build is locally signed for development.

To inventory verified local archives without running Wine, use the standard
library tool below. Supply the Devel and Staging 11.23 packages in that order.
The output contains the source pins, relative members, installed names, byte
counts and hashes. The tool fails when either input or the selected files differ.
It does not download, host or redistribute any libraries.

```bash
python3 scripts/runtime_inventory.py /path/to/wine-devel-11.23-macos-x64.tar.xz \
    /path/to/wine-staging-11.23-macos-x64.tar.xz
```

See the [delivery plan](../docs/project/native-roadmap.md) for milestones and limits.
