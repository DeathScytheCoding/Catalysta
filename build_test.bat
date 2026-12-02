@echo off
set "MSVC_VER=14.41.34120"
set "KIT_VER=10.0.22621.0"
set "TOOLCHAIN=C:\Users\popcheese\.rustup\toolchains\stable-x86_64-pc-windows-msvc\bin"
set "MSVC=C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Tools\MSVC\%MSVC_VER%"
set "WINKIT=C:\Program Files (x86)\Windows Kits\10"

set "PATH=%TOOLCHAIN%;%MSVC%\bin\Hostx64\x64;%WINKIT%\bin\x64\%KIT_VER%;%PATH%"
set "LIB=%WINKIT%\lib\x64\%KIT_VER%;%MSVC%\lib\x64"
set "INCLUDE=%WINKIT%\include\x64\%KIT_VER%;%MSVC%\include\x64"

cd /d "e:\Software Projects\Catalysta"
cargo test --workspace > out3.txt 2>&1
echo TEST_EXIT_CODE %EXITCODE% >> out3.txt
