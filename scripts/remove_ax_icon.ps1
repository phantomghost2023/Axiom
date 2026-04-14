# Axiom File Icon Unregistration Script
# This PowerShell script removes .ax and .axiom file associations from Windows

Write-Host "========================================" -ForegroundColor Cyan
Write-Host "  Axiom File Icon Removal Tool" -ForegroundColor Cyan
Write-Host "========================================" -ForegroundColor Cyan
Write-Host ""

Write-Host "⚠️  This will remove:" -ForegroundColor Yellow
Write-Host "  - Custom icon for .ax files" -ForegroundColor White
Write-Host "  - Custom icon for .axiom files" -ForegroundColor White
Write-Host "  - Default editor association (VS Code)" -ForegroundColor White
Write-Host "  - Context menu entries" -ForegroundColor White
Write-Host ""

$confirm = Read-Host "Are you sure you want to remove Axiom file associations? (y/n)"

if ($confirm -ne 'y') {
    Write-Host "Aborted. No changes were made." -ForegroundColor Yellow
    exit 0
}

Write-Host ""
Write-Host "🗑️  Removing file associations..." -ForegroundColor Cyan
Write-Host ""

try {
    # Remove .ax extension
    if (Test-Path "Registry::HKEY_CLASSES_ROOT\.ax") {
        Remove-Item -Path "Registry::HKEY_CLASSES_ROOT\.ax" -Force
        Write-Host "✅ Removed .ax extension" -ForegroundColor Green
    } else {
        Write-Host "⚠️  .ax extension not found (already removed)" -ForegroundColor Yellow
    }

    # Remove Axiom.SourceFile type
    if (Test-Path "Registry::HKEY_CLASSES_ROOT\Axiom.SourceFile") {
        Remove-Item -Path "Registry::HKEY_CLASSES_ROOT\Axiom.SourceFile" -Recurse -Force
        Write-Host "✅ Removed Axiom.SourceFile type" -ForegroundColor Green
    } else {
        Write-Host "⚠️  Axiom.SourceFile type not found (already removed)" -ForegroundColor Yellow
    }

    # Remove .axiom extension
    if (Test-Path "Registry::HKEY_CLASSES_ROOT\.axiom") {
        Remove-Item -Path "Registry::HKEY_CLASSES_ROOT\.axiom" -Force
        Write-Host "✅ Removed .axiom extension" -ForegroundColor Green
    } else {
        Write-Host "⚠️  .axiom extension not found (already removed)" -ForegroundColor Yellow
    }

    Write-Host ""
    Write-Host "========================================" -ForegroundColor Cyan
    Write-Host "  ✅ Removal Complete!" -ForegroundColor Green
    Write-Host "========================================" -ForegroundColor Cyan
    Write-Host ""
    Write-Host "🔄 To apply changes, refresh the icon cache:" -ForegroundColor Yellow
    Write-Host ""
    
    $refresh = Read-Host "Refresh icon cache now? (y/n)"
    if ($refresh -eq 'y') {
        Write-Host "🔄 Refreshing icon cache..." -ForegroundColor Cyan
        ie4uinit.exe -show
        Write-Host "✅ Icon cache refreshed!" -ForegroundColor Green
    }

    Write-Host ""
    Write-Host "📝 Note: Files will return to their default Windows icons." -ForegroundColor White

} catch {
    Write-Host ""
    Write-Host "❌ ERROR: $($_.Exception.Message)" -ForegroundColor Red
    Write-Host ""
    Write-Host "Troubleshooting:" -ForegroundColor Yellow
    Write-Host "1. Run PowerShell as Administrator" -ForegroundColor White
    Write-Host "2. Close any programs that might be using .ax files" -ForegroundColor White
    exit 1
}

Write-Host ""
Write-Host "🎉 All done! Axiom file associations have been removed." -ForegroundColor Green
