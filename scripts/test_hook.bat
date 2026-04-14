@echo off
REM Axiom Pre-Commit Security Test
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0pre_commit_hook.ps1"
