# Axiom File Icon Registration Script
# This PowerShell script registers .ax and .axiom file icons with Windows
# Run as Administrator for best results

Write-Host "========================================" -ForegroundColor Cyan
Write-Host "  Axiom File Icon Registration Tool" -ForegroundColor Cyan
Write-Host "========================================" -ForegroundColor Cyan
Write-Host ""

# Configuration
$projectPath = "C:\Users\bainb\Desktop\Coding\My Programming Languages\Axiom"
$iconPath = "$projectPath\assets\icons\AXIOM ICON.ico"
$vscodePath = "C:\Users\bainb\AppData\Local\Programs\Microsoft VS Code\Code.exe"

# Verify icon exists
if (-Not (Test-Path $iconPath)) {
    Write-Host "❌ ERROR: Icon file not found at: $iconPath" -ForegroundColor Red
    Write-Host "Please ensure the icon file exists before running this script." -ForegroundColor Yellow
    exit 1
}

# Verify VS Code exists (optional, but recommended)
if (-Not (Test-Path $vscodePath)) {
    Write-Host "⚠️  WARNING: VS Code not found at: $vscodePath" -ForegroundColor Yellow
    Write-Host "The file association will still work, but you may need to update the editor path." -ForegroundColor Yellow
    Write-Host ""
}

Write-Host "📁 Project Path: $projectPath" -ForegroundColor Green
Write-Host "🎨 Icon Path: $iconPath" -ForegroundColor Green
Write-Host "💻 Editor: VS Code" -ForegroundColor Green
Write-Host ""

# Check for administrator privileges
$isAdmin = ([Security.Principal.WindowsPrincipal] [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)

if (-Not $isAdmin) {
    Write-Host "⚠️  WARNING: Not running as Administrator" -ForegroundColor Yellow
    Write-Host "Some registry operations may fail. Consider running as Administrator." -ForegroundColor Yellow
    Write-Host ""
    $continue = Read-Host "Continue anyway? (y/n)"
    if ($continue -ne 'y') {
        Write-Host "Aborted." -ForegroundColor Red
        exit 0
    }
}

Write-Host "📝 Registering file associations..." -ForegroundColor Cyan
Write-Host ""

try {
    # Register .ax extension
    New-Item -Path "Registry::HKEY_CLASSES_ROOT\.ax" -Force | Out-Null
    Set-ItemProperty -Path "Registry::HKEY_CLASSES_ROOT\.ax" -Name "(Default)" -Value "Axiom.SourceFile"
    Write-Host "✅ Registered .ax extension" -ForegroundColor Green

    # Register file type description
    New-Item -Path "Registry::HKEY_CLASSES_ROOT\Axiom.SourceFile" -Force | Out-Null
    Set-ItemProperty -Path "Registry::HKEY_CLASSES_ROOT\Axiom.SourceFile" -Name "(Default)" -Value "Axiom Source File"
    Write-Host "✅ Registered file type description" -ForegroundColor Green

    # Set icon
    New-Item -Path "Registry::HKEY_CLASSES_ROOT\Axiom.SourceFile\DefaultIcon" -Force | Out-Null
    Set-ItemProperty -Path "Registry::HKEY_CLASSES_ROOT\Axiom.SourceFile\DefaultIcon" -Name "(Default)" -Value "`"$iconPath`,0`""
    Write-Host "✅ Set custom icon" -ForegroundColor Green

    # Set default editor (VS Code)
    New-Item -Path "Registry::HKEY_CLASSES_ROOT\Axiom.SourceFile\shell\open\command" -Force | Out-Null
    Set-ItemProperty -Path "Registry::HKEY_CLASSES_ROOT\Axiom.SourceFile\shell\open\command" -Name "(Default)" -Value "`"$vscodePath`" `"%1`""
    Write-Host "✅ Set VS Code as default editor" -ForegroundColor Green

    # Add context menu
    New-Item -Path "Registry::HKEY_CLASSES_ROOT\Axiom.SourceFile\shell\edit" -Force | Out-Null
    Set-ItemProperty -Path "Registry::HKEY_CLASSES_ROOT\Axiom.SourceFile\shell\edit" -Name "(Default)" -Value "&Edit with Axiom Compiler"
    
    New-Item -Path "Registry::HKEY_CLASSES_ROOT\Axiom.SourceFile\shell\edit\command" -Force | Out-Null
    Set-ItemProperty -Path "Registry::HKEY_CLASSES_ROOT\Axiom.SourceFile\shell\edit\command" -Name "(Default)" -Value "`"$vscodePath`" `"%1`""
    Write-Host "✅ Added context menu entry" -ForegroundColor Green

    # Register .axiom extension (optional)
    New-Item -Path "Registry::HKEY_CLASSES_ROOT\.axiom" -Force | Out-Null
    Set-ItemProperty -Path "Registry::HKEY_CLASSES_ROOT\.axiom" -Name "(Default)" -Value "Axiom.SourceFile"
    Write-Host "✅ Registered .axiom extension" -ForegroundColor Green

    Write-Host ""
    Write-Host "========================================" -ForegroundColor Cyan
    Write-Host "  ✅ Registration Complete!" -ForegroundColor Green
    Write-Host "========================================" -ForegroundColor Cyan
    Write-Host ""
    Write-Host "🔄 To see the icons, you need to refresh the icon cache:" -ForegroundColor Yellow
    Write-Host ""
    Write-Host "Option 1: Restart Windows Explorer" -ForegroundColor White
    Write-Host "  - Open Task Manager (Ctrl+Shift+Esc)" -ForegroundColor Gray
    Write-Host "  - Find 'Windows Explorer'" -ForegroundColor Gray
    Write-Host "  - Right-click → 'Restart'" -ForegroundColor Gray
    Write-Host ""
    Write-Host "Option 2: Run this command:" -ForegroundColor White
    Write-Host "  ie4uinit.exe -show" -ForegroundColor Cyan
    Write-Host ""
    
    $refresh = Read-Host "Refresh icon cache now? (y/n)"
    if ($refresh -eq 'y') {
        Write-Host "🔄 Refreshing icon cache..." -ForegroundColor Cyan
        ie4uinit.exe -show
        Write-Host "✅ Icon cache refreshed!" -ForegroundColor Green
    }

} catch {
    Write-Host ""
    Write-Host "❌ ERROR: $($_.Exception.Message)" -ForegroundColor Red
    Write-Host ""
    Write-Host "Troubleshooting:" -ForegroundColor Yellow
    Write-Host "1. Run PowerShell as Administrator" -ForegroundColor White
    Write-Host "2. Check that the icon file path is correct" -ForegroundColor White
    Write-Host "3. Close any programs that might be using .ax files" -ForegroundColor White
    exit 1
}

Write-Host ""
Write-Host "🎉 All done! Your .ax files now have the Axiom icon!" -ForegroundColor Green
