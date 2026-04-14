# 🛠️ Scripts Directory

Utility scripts for the Axiom project.

## 🔒 Security Tools (IMPORTANT!)

### Pre-Commit Security Hook
Automatically scans for accidentally committed secrets before each commit.

**Installation:**
```powershell
.\scripts\install_pre_commit_hook.ps1
```

**What it does:**
- 🔍 Scans staged files for hardcoded passwords, API keys, tokens
- 🚫 Blocks commits that contain credentials
- ⚠️ Warns about potentially sensitive files
- ✅ Allows clean commits to proceed

**Manual Testing:**
```powershell
.\scripts\test_hook.bat
```

### Security Documentation
- See [SECURITY.md](../SECURITY.md) for the complete security guide
- See [.env.example](../.env.example) for a safe configuration template
- See [SECURITY_SUMMARY.md](../SECURITY_SUMMARY.md) for a quick implementation summary

### Installing the Pre-Commit Hook
1. Run the installer:
```powershell
.\scripts\install_pre_commit_hook.ps1
```
2. Stage files and commit as normal:
```powershell
git add .
git commit -m "Your commit message"
```
3. If a secret is detected, the hook will stop the commit.

### Manual Security Scan Test
```powershell
.\scripts\test_hook.bat
```

---

## Icon & File Association Scripts

- `setup_ax_icon.ps1` - Register Axiom file icons (.ax, .axiom) with Windows
- `remove_ax_icon.ps1` - Remove Axiom file associations from Windows
- `register_ax_icon.reg` - Registry script for file icon association (quick method)
- `unregister_ax_icon.reg` - Registry script to remove file associations

### Usage

**PowerShell (Recommended):**
```powershell
Right-click setup_ax_icon.ps1 → "Run with PowerShell"
```

**Registry (Quick):**
```
Double-click register_ax_icon.reg → Click "Yes"
```

## Benchmark & Testing Scripts

- `rax_vs_py_bench.py` - Benchmark comparison between Rust (RAx) and Python compilers
- `test_global_backend.py` - Test script for global backend functionality
- `patch_parser.py` - Parser patching utility

## Running Scripts

### PowerShell Scripts
```powershell
# Right-click and "Run with PowerShell"
# OR
.\scripts\setup_ax_icon.ps1
```

### Python Scripts
```powershell
python scripts\rax_vs_py_bench.py
python scripts\test_global_backend.py
python scripts\patch_parser.py
```

## Note

These are development utilities and are not required for normal Axiom usage.
