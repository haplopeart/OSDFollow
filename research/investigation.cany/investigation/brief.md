# Brief

**Question:** Recreate the core features of Microsoft CMTrace (SMS/MDT log viewer) as a new free, open-source desktop program written in Rust (eframe/egui), portable to Linux/macOS/BSD.

**Purpose:** Person does not code; wants a portable CMTrace replacement for reading ConfigMgr/MDT .log files.

**Targets:**
- M:\Program Files\Microsoft Deployment Toolkit\Bin\DeploymentWorkbench.msc

**Constraints:**
- Rust + eframe/egui mandatory. CMTrace.exe itself not found on this machine (searched M:\, Program Files, App Paths). Build must be self-contained in app/.

