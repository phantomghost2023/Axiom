# Axiom Pre-Commit Security Hook
# This script scans for accidentally committed secrets before allowing commits
# Install: Copy to .git/hooks/pre-commit and make executable

Write-Host "🔒 Running security scan before commit..." -ForegroundColor Cyan
Write-Host ""

$foundIssues = $false

# Patterns to search for (common credential leaks)
$secretPatterns = @(
    @{ Pattern = 'password\s*[:=]\s*["''][^"'']{8,}["'']'; Name = "Hardcoded password" },
    @{ Pattern = 'api[_-]?key\s*[:=]\s*["''][^"'']{8,}["'']'; Name = "Hardcoded API key" },
    @{ Pattern = 'secret[_-]?key\s*[:=]\s*["''][^"'']{8,}["'']'; Name = "Hardcoded secret key" },
    @{ Pattern = 'access[_-]?token\s*[:=]\s*["''][^"'']{8,}["'']'; Name = "Hardcoded access token" },
    @{ Pattern = 'bearer\s+[A-Za-z0-9\._\-]{20,}'; Name = "Bearer token" },
    @{ Pattern = 'sk-[A-Za-z0-9]{20,}'; Name = "OpenAI-style API key" },
    @{ Pattern = 'AKIA[0-9A-Z]{16}'; Name = "AWS access key ID" },
    @{ Pattern = 'ASIA[0-9A-Z]{16}'; Name = "AWS session access key ID" },
    @{ Pattern = 'A3T[A-Z0-9]{16}'; Name = "AWS access key ID-like token" },
    @{ Pattern = 'ghp_[A-Za-z0-9_]{36}'; Name = "GitHub personal access token" },
    @{ Pattern = 'xox[boprs]-[A-Za-z0-9\-]{10,}'; Name = "Slack token" },
    @{ Pattern = 'ya29\.[A-Za-z0-9\-_]+'; Name = "Google OAuth token" },
    @{ Pattern = '-----BEGIN (RSA |EC |DSA |OPENSSH )?PRIVATE KEY-----'; Name = "Private key file" }
)

# Files to scan (staged files only)
$stagedFiles = git diff --cached --name-only --diff-filter=ACM 2>$null

if (-not $stagedFiles) {
    Write-Host "✅ No files staged for commit." -ForegroundColor Green
    exit 0
}

Write-Host "📝 Scanning $($stagedFiles.Count) staged file(s)..." -ForegroundColor Yellow
Write-Host ""

foreach ($file in $stagedFiles) {
    # Skip binary files and common non-code files
    $extension = [System.IO.Path]::GetExtension($file).ToLower()
    $skipExtensions = @('.exe', '.dll', '.png', '.jpg', '.gif', '.ico', '.pdf', '.md')
    
    if ($skipExtensions -contains $extension) {
        continue
    }
    
    # Skip if file doesn't exist (deleted files)
    if (-not (Test-Path $file)) {
        continue
    }
    
    # Check for sensitive filenames
    $filename = [System.IO.Path]::GetFileName($file).ToLower()
    if ($filename -match '(secret|password|credential|\.env|private)') {
        Write-Host "⚠️  WARNING: Potentially sensitive file: $file" -ForegroundColor Yellow
        $foundIssues = $true
    }
    
    # Scan file content for secrets
    try {
        $content = Get-Content $file -Raw -ErrorAction Stop
        
        foreach ($pattern in $secretPatterns) {
            if ($content -match $pattern.Pattern) {
                Write-Host "🚨 CRITICAL: $($pattern.Name) found in $file" -ForegroundColor Red
                Write-Host "   Pattern: $($pattern.Pattern)" -ForegroundColor Gray
                $foundIssues = $true
            }
        }
    } catch {
        # Skip files that can't be read
    }
}

Write-Host ""

if ($foundIssues) {
    Write-Host "========================================" -ForegroundColor Red
    Write-Host "  🚨 SECURITY ISSUES DETECTED!" -ForegroundColor Red
    Write-Host "========================================" -ForegroundColor Red
    Write-Host ""
    Write-Host "Potential secrets detected in staged files." -ForegroundColor Yellow
    Write-Host "Please review and remove them before committing." -ForegroundColor Yellow
    Write-Host ""
    Write-Host "If these are false positives, you can bypass this check with:" -ForegroundColor Gray
    Write-Host "  git commit --no-verify" -ForegroundColor Cyan
    Write-Host ""
    Write-Host "However, NEVER commit real credentials!" -ForegroundColor Red
    Write-Host ""
    
    exit 1
} else {
    Write-Host "✅ No secrets detected. Commit allowed." -ForegroundColor Green
    exit 0
}
