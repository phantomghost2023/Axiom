# 🔒 Security Guide for Axiom Project

## Sensitive Data Protection

This project's `.gitignore` is configured to prevent accidental commits of sensitive information.

## What's Protected

The `.gitignore` file automatically excludes:

### 🔑 Credentials & Keys
- Environment files (`.env`, `.env.*`)
- API keys and secrets
- Password files
- Private keys (`.key`, `.pem`, `.p12`)
- Certificates (`.cert`, `.crt`)

### ☁️ Cloud Provider Credentials
- **AWS**: `.aws/`, credential files
- **Azure**: `.azure/`, authentication files
- **GCP**: `gcloud/`, service account keys

### 🗄️ Database & Storage
- Database files (`.db`, `.sqlite`)
- Connection strings
- Configuration files with secrets

### 🔐 System Credentials
- SSH keys (`.ssh/`)
- Kubernetes configs (`.kube/`)
- Docker credentials (`.docker/`)

### 💾 Caches & Tokens
- Authentication tokens
- Package manager credentials (`.npmrc`, `.nuget/`)
- Token caches

## Best Practices

### ✅ DO:
1. **Use environment variables** for all secrets
   ```python
   import os
   api_key = os.environ.get("API_KEY")
   ```

2. **Create `.env.example`** with placeholder values
   ```
   API_KEY=your_api_key_here
   DATABASE_URL=postgresql://user:pass@localhost/db
   ```

3. **Use secret management tools**
   - Azure Key Vault
   - AWS Secrets Manager
   - HashiCorp Vault
   - GitHub Secrets (for CI/CD)

4. **Rotate credentials regularly**

5. **Use different credentials** for development vs production

### ❌ NEVER:
1. **Hardcode secrets** in source code
   ```python
   # BAD!
   api_key = "sk-1234567890abcdef"
   
   # GOOD!
   api_key = os.environ.get("API_KEY")
   ```

2. **Commit `.env` files** (use `.env.example` instead)

3. **Share credentials** via email or chat

4. **Use production credentials** in development

5. **Store passwords** in plain text

## If You Accidentally Commit Secrets

### Immediate Actions:

1. **Rotate the credential immediately**
   - Change passwords
   - Regenerate API keys
   - Revoke access tokens

2. **Remove from Git history** (if not yet pushed):
   ```bash
   git rm --cached <file>
   git commit -m "Remove sensitive file"
   ```

3. **If already pushed to remote**:
   - Rotate credentials FIRST
   - Then use `git filter-branch` or BFG Repo-Cleaner
   - Force push (be aware this rewrites history)

4. **Report the incident** to your security team

### Using BFG Repo-Cleaner:
```bash
# Install BFG
# https://rtyley.github.io/bfg-repo-cleaner/

# Remove sensitive files from history
bfg --delete-files *.env
bfg --delete-files credentials.json

# Clean up
git reflog expire --expire=now --all
git gc --prune=now --aggressive
```

## Environment File Template

Create `.env.example` in your project root:

```bash
# Axiom Configuration Template
# Copy this file to .env and fill in your values

# API Keys (if using external services)
API_KEY=your_api_key_here
API_SECRET=your_api_secret_here

# Database (if applicable)
DATABASE_URL=postgresql://user:password@localhost:5432/axiom

# Cloud Provider (if applicable)
AWS_ACCESS_KEY_ID=your_access_key
AWS_SECRET_ACCESS_KEY=your_secret_key
AZURE_SUBSCRIPTION_ID=your_subscription_id

# DO NOT COMMIT THE .env FILE!
```

## Verification

Before committing, always check:

```bash
# See what will be committed
git status

# Check for sensitive patterns
grep -r "password\|secret\|key\|token" --include="*.py" --include="*.rs" .

# Review the diff
git diff --cached
```

## Pre-Commit Security Hook

A PowerShell hook is available in `scripts/pre_commit_hook.ps1` and can be installed with:

```powershell
.\scripts\install_pre_commit_hook.ps1
```

The hook scans staged files for tokens, keys, private key headers, secret filenames, and other common leak patterns. If a potential secret is detected, the commit is blocked.

## Tools & Resources

- **Git-secrets**: Prevents committing secrets
  ```bash
  git secrets --install
  git secrets --register-aws
  ```

- **TruffleHog**: Scans for secrets in Git history
  ```bash
  pip install trufflehog
  trufflehog .
  ```

- **Detect-secrets**: Yelp's secret detection tool
  ```bash
  pip install detect-secrets
  detect-secrets scan
  ```

## Questions?

If you're unsure whether something should be committed:
1. Ask the project maintainers
2. When in doubt, DON'T commit it
3. Use environment variables or secret managers

---

**Remember:** Once a secret is in Git history, it's considered compromised. Always rotate and treat it as public!
