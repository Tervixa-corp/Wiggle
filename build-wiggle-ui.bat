@echo off
title wiggle-ui build
cd /d "%~dp0crates\wiggle-ui"
cargo build --release
echo.
echo BUILD EXIT CODE: %errorlevel%
pause
