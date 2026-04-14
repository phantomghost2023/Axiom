@echo off
REM Axiom Pre-Commit Security Check
REM Run this manually to test: scripts\install_pre_commit_hook.bat

powershell -NoProfile -ExecutionPolicy Bypass -File "scripts\pre_commit_hook.ps1"
