@echo off
setlocal EnableExtensions
cd /d "%~dp0"
title Smooth U - Build ^& Push Git

set "PS_EXE=powershell"
set "IS_PWSH=0"
where pwsh >nul 2>&1
if not errorlevel 1 (
    set "PS_EXE=pwsh"
    set "IS_PWSH=1"
)

where git >nul 2>&1
if errorlevel 1 (
    echo [LOI] Khong tim thay lenh 'git' trong PATH.
    goto :fail
)
where cargo >nul 2>&1
if errorlevel 1 (
    echo [LOI] Khong tim thay lenh 'cargo' trong PATH.
    goto :fail
)
if not exist "Cargo.toml" (
    echo [LOI] Khong tim thay Cargo.toml trong thu muc hien tai.
    goto :fail
)

set "BRANCH="
for /f "usebackq delims=" %%i in (`git rev-parse --abbrev-ref HEAD ^<nul 2^>nul`) do set "BRANCH=%%i"
if not defined BRANCH (
    echo [LOI] Thu muc nay khong phai la git repository.
    goto :fail
)
if "%BRANCH%"=="HEAD" (
    echo [LOI] Dang o trang thai detached HEAD. Hay checkout mot nhanh truoc khi chay.
    goto :fail
)

set "REMOTE_URL="
for /f "usebackq delims=" %%i in (`git remote get-url origin ^<nul 2^>nul`) do set "REMOTE_URL=%%i"
if not defined REMOTE_URL set "REMOTE_URL=(chua cau hinh origin)"

set "REPO_WEB="
set "REPO_SLUG="
for /f "usebackq tokens=1,2 delims=|" %%a in (`%PS_EXE% -NoProfile -InputFormat None -ExecutionPolicy Bypass -Command "$u=($env:REMOTE_URL).Trim(); if($u -match '^git@github\.com:(.+?)(?:\.git)?$'){$s=$Matches[1]; Write-Output ('https://github.com/'+$s+'|'+$s)} elseif($u -match '^https?://github\.com/(.+?)(?:\.git)?/?$'){$s=$Matches[1].TrimEnd('/'); Write-Output ('https://github.com/'+$s+'|'+$s)}" ^<nul`) do (
    set "REPO_WEB=%%a"
    set "REPO_SLUG=%%b"
)

set "CUR_VER="
set "SUGGEST_REL="
set "SUGGEST_PRE="
for /f "usebackq tokens=1-3 delims=|" %%a in (`%PS_EXE% -NoProfile -InputFormat None -ExecutionPolicy Bypass -Command "$q=[char]34; $t=[IO.File]::ReadAllText('Cargo.toml'); if($t -match ('(?ms)\[workspace\.package\][^\[]*?\r?\nversion\s*=\s*'+$q+'([^'+$q+']+)'+$q)){$v=$Matches[1]; $rel=$v; $pre=''; if($v -match '^(\d+)\.(\d+)\.(\d+)$'){$n=$Matches[1]+'.'+$Matches[2]+'.'+([int]$Matches[3]+1); $rel=$n; $pre=$n+'-beta.1'} elseif($v -match '^(\d+\.\d+\.\d+)-(.+)$'){$b=$Matches[1]; $s=$Matches[2]; $rel=$b; if($s -match '^(.*\.)(\d+)$'){$pre=$b+'-'+$Matches[1]+([int]$Matches[2]+1)} else {$pre=$b+'-'+$s+'.1'}}; Write-Output ($v+'|'+$rel+'|'+$pre)}" ^<nul`) do (
    set "CUR_VER=%%a"
    set "SUGGEST_REL=%%b"
    set "SUGGEST_PRE=%%c"
)
if not defined CUR_VER (
    echo [LOI] Khong doc duoc version trong [workspace.package] cua Cargo.toml.
    goto :fail
)

:menu
cls
echo ============================================================
echo   Smooth U - Build, Dong Goi ^& Push Git
echo ============================================================
echo   Nhanh hien tai : %BRANCH%
echo   Remote origin  : %REMOTE_URL%
echo   Version Cargo  : %CUR_VER%
echo ============================================================
echo.
echo   Chon che do thuc hien:
echo     [1] Release chinh thuc        (Build x64 + Upload thang len GitHub Release; Git build arm64)
echo     [2] Pre-release - thu nghiem  (Build x64 + Upload thang Pre-release; Git build arm64)
echo     [3] Build ^& Push code thuong  (Khong tao tag / release)
echo     [4] Chi Build ^& dong goi      (Cuc bo, khong commit / push)
echo     [0] Thoat
echo.
set "CHOICE="
set /p "CHOICE=Nhap lua chon [1-4, 0]: "
if not defined CHOICE goto :menu_invalid
if "%CHOICE%"=="0" goto :cancel
if "%CHOICE%"=="1" goto :mode_release
if "%CHOICE%"=="2" goto :mode_prerelease
if "%CHOICE%"=="3" goto :mode_push_only
if "%CHOICE%"=="4" goto :mode_build_only

:menu_invalid
echo.
echo [!] Lua chon khong hop le. Nhan phim bat ky de chon lai...
pause >nul
goto :menu

:mode_release
set "MODE=RELEASE"
set "MODE_LABEL=Release chinh thuc"
goto :ask_version_release

:mode_prerelease
set "MODE=PRERELEASE"
set "MODE_LABEL=Pre-release - thu nghiem"
goto :ask_version_prerelease

:mode_push_only
set "MODE=PUSH_ONLY"
set "MODE_LABEL=Build va Push code thuong"
goto :ask_version_optional

:mode_build_only
set "MODE=BUILD_ONLY"
set "MODE_LABEL=Chi Build va dong goi cuc bo"
goto :ask_version_optional

:ask_version_release
echo.
echo --- Nhap phien ban Release chinh thuc ---
echo Luu y: Release chinh thuc se duoc trinh cap nhat tu dong trong Smooth U nhan dien.
set "RAW_VER="
set /p "RAW_VER=Nhap version (VD: 0.6.4) [Mac dinh: %SUGGEST_REL%]: "
if not defined RAW_VER set "RAW_VER=%SUGGEST_REL%"
set "VER_KIND=release"
call :validate_version
if "%VAL_STATUS%"=="OK" (
    set "NEW_VER=%VAL_DATA%"
    set "TAG=v%VAL_DATA%"
    goto :check_tag
)
echo [!] %VAL_DATA%
goto :ask_version_release

:ask_version_prerelease
echo.
echo --- Nhap phien ban Pre-release ---
echo Luu y: Tag co hau to '-...' se tu dong duoc danh dau la Pre-release tren GitHub
echo        va KHONG tu dong day cho nguoi dung ban chinh thuc.
set "RAW_VER="
set /p "RAW_VER=Nhap version (VD: 0.6.4-beta.1, 0.6.4-rc.1) [Mac dinh: %SUGGEST_PRE%]: "
if not defined RAW_VER set "RAW_VER=%SUGGEST_PRE%"
set "VER_KIND=prerelease"
call :validate_version
if "%VAL_STATUS%"=="OK" (
    set "NEW_VER=%VAL_DATA%"
    set "TAG=v%VAL_DATA%"
    goto :check_tag
)
if "%VAL_STATUS%"=="NEED_SUFFIX" goto :ask_prerelease_suffix
echo [!] %VAL_DATA%
goto :ask_version_prerelease

:ask_prerelease_suffix
set "BASE_VER=%VAL_DATA%"
set "PRE_SUFFIX="
set /p "PRE_SUFFIX=Nhap hau to pre-release cho %BASE_VER% (VD: beta.1, rc.1, alpha.1) [Mac dinh: beta.1]: "
if not defined PRE_SUFFIX set "PRE_SUFFIX=beta.1"
for /f "usebackq delims=" %%i in (`%PS_EXE% -NoProfile -InputFormat None -ExecutionPolicy Bypass -Command "($env:PRE_SUFFIX).Trim().TrimStart('-')" ^<nul`) do set "PRE_SUFFIX=%%i"
set "RAW_VER=%BASE_VER%-%PRE_SUFFIX%"
set "VER_KIND=prerelease"
call :validate_version
if "%VAL_STATUS%"=="OK" (
    set "NEW_VER=%VAL_DATA%"
    set "TAG=v%VAL_DATA%"
    goto :check_tag
)
echo [!] %VAL_DATA%
goto :ask_version_prerelease

:ask_version_optional
echo.
echo --- Phien ban ^(Tuy chon^) ---
set "TAG="
set "RAW_VER="
set /p "RAW_VER=Nhap version moi (de trong de giu nguyen %CUR_VER%): "
if not defined RAW_VER (
    set "NEW_VER=%CUR_VER%"
    goto :ask_options
)
set "VER_KIND=any"
call :validate_version
if "%VAL_STATUS%"=="OK" (
    set "NEW_VER=%VAL_DATA%"
    goto :ask_options
)
echo [!] %VAL_DATA%
goto :ask_version_optional

:check_tag
echo Dang kiem tra tag %TAG%...
git rev-parse -q --verify "refs/tags/%TAG%" <nul >nul 2>&1
if not errorlevel 1 (
    echo [!] Tag '%TAG%' da ton tai o local! Hay nhap version khac.
    if "%MODE%"=="RELEASE" goto :ask_version_release
    goto :ask_version_prerelease
)
git ls-remote --exit-code --tags origin "refs/tags/%TAG%" <nul >nul 2>&1
set "LS_ERR=%ERRORLEVEL%"
if "%LS_ERR%"=="0" (
    echo [!] Tag '%TAG%' da ton tai tren remote origin! Hay nhap version khac.
    if "%MODE%"=="RELEASE" goto :ask_version_release
    goto :ask_version_prerelease
)
if not "%LS_ERR%"=="2" (
    echo [CANH BAO] Khong kiem tra duoc tag tren remote origin ^(co the do mang/quyen^). Tiep tuc voi tag %TAG%.
)
goto :ask_options

:ask_options
set "RUN_BUILD=1"
if not "%MODE%"=="PUSH_ONLY" goto :ask_test_opt

echo.
set "ANS_BUILD="
set /p "ANS_BUILD=Co build ban release & dong goi truoc khi push? [Y/n]: "
if /i "%ANS_BUILD%"=="n" set "RUN_BUILD=0"
if /i "%ANS_BUILD%"=="no" set "RUN_BUILD=0"

:ask_test_opt
echo.
if "%MODE%"=="RELEASE" goto :ask_test_default_y
if "%MODE%"=="PRERELEASE" goto :ask_test_default_y
set "RUN_TEST=0"
set "ANS_TEST="
set /p "ANS_TEST=Chay 'cargo test --workspace' truoc? [y/N]: "
if /i "%ANS_TEST%"=="y" set "RUN_TEST=1"
if /i "%ANS_TEST%"=="yes" set "RUN_TEST=1"
goto :ask_commit

:ask_test_default_y
set "RUN_TEST=1"
set "ANS_TEST="
set /p "ANS_TEST=Chay 'cargo test --workspace' truoc khi push tag? [Y/n]: "
if /i "%ANS_TEST%"=="n" set "RUN_TEST=0"
if /i "%ANS_TEST%"=="no" set "RUN_TEST=0"

:ask_commit
set "COMMIT_MSG="
if "%MODE%"=="BUILD_ONLY" goto :confirm

if "%MODE%"=="RELEASE" set "DEFAULT_MSG=Release v%NEW_VER%"
if "%MODE%"=="PRERELEASE" set "DEFAULT_MSG=Pre-release v%NEW_VER%"
if "%MODE%"=="PUSH_ONLY" set "DEFAULT_MSG=Update Smooth U %NEW_VER%"

echo.
set /p "COMMIT_MSG=Nhap noi dung commit [Mac dinh: %DEFAULT_MSG%]: "
if not defined COMMIT_MSG set "COMMIT_MSG=%DEFAULT_MSG%"

:confirm
set "VER_CHANGED=0"
if not "%NEW_VER%"=="%CUR_VER%" set "VER_CHANGED=1"

set "HAS_TOKEN=0"
if not defined TAG goto :show_confirm
if not defined REPO_SLUG (
    echo [LOI] Khong xac dinh duoc GitHub repository tu origin '%REMOTE_URL%'.
    goto :fail
)
for /f "usebackq delims=" %%i in (`%PS_EXE% -NoProfile -InputFormat None -ExecutionPolicy Bypass -Command "$ok=$false; foreach($n in 'SMOOTH_GH_TOKEN','GITHUB_TOKEN'){if([Environment]::GetEnvironmentVariable($n,'Process') -or [Environment]::GetEnvironmentVariable($n,'User')){$ok=$true}}; if($ok){'1'}else{'0'}" ^<nul`) do set "HAS_TOKEN=%%i"
if not "%HAS_TOKEN%"=="1" (
    echo.
    echo [!] Chua tim thay bien moi truong SMOOTH_GH_TOKEN ^(hoac GITHUB_TOKEN^) de upload GitHub Release.
    echo     Hay chay PowerShell: [Environment]::SetEnvironmentVariable^('SMOOTH_GH_TOKEN','ghp_xxx','User'^)
    goto :fail
)

:show_confirm
echo.
echo ============================================================
echo   XAC NHAN THUC HIEN
echo ============================================================
echo   Che do         : %MODE_LABEL%
echo   Nhanh Git      : %BRANCH%
echo   Version        : %CUR_VER% -^> %NEW_VER%
if defined TAG echo   Tag Git        : %TAG%
if defined TAG echo   Upload x64     : Truc tiep tu may len GitHub Release ^(%REPO_SLUG%^)
if defined TAG echo   Build arm64    : GitHub Actions tu dong build ^& bo sung vao Release
if "%RUN_TEST%"=="1" echo   Chay test      : Co ^(cargo test --workspace^)
if "%RUN_TEST%"=="0" echo   Chay test      : Khong
if "%RUN_BUILD%"=="1" echo   Build ^& goi    : Co ^(target\release\smooth.exe + out\Smooth-U.exe + zip^)
if "%RUN_BUILD%"=="0" echo   Build ^& goi    : Khong
if not "%MODE%"=="BUILD_ONLY" (
    %PS_EXE% -NoProfile -InputFormat None -ExecutionPolicy Bypass -Command "Write-Host ('  Commit         : ' + $env:COMMIT_MSG)" <nul
    echo.
    echo   Trang thai file hien tai ^(git status -s^):
    git status --short <nul
)
echo ============================================================
echo.
set "CONFIRM="
if "%MODE%"=="BUILD_ONLY" goto :confirm_build_only

set /p "CONFIRM=Xac nhan bat dau build va push len Git? [y/N]: "
if /i "%CONFIRM%"=="y" goto :execute
if /i "%CONFIRM%"=="yes" goto :execute
goto :cancel

:confirm_build_only
set /p "CONFIRM=Bat dau build? [Y/n]: "
if /i "%CONFIRM%"=="n" goto :cancel
if /i "%CONFIRM%"=="no" goto :cancel
goto :execute

:execute
set "CARGO_MODIFIED=0"

if "%VER_CHANGED%"=="0" goto :step_test
echo.
echo [1/6] Dang cap nhat version trong Cargo.toml thanh %NEW_VER%...
%PS_EXE% -NoProfile -InputFormat None -ExecutionPolicy Bypass -Command "$q=[char]34; $p=(Resolve-Path 'Cargo.toml').Path; $t=[IO.File]::ReadAllText($p); $re=[regex]('(?ms)(\[workspace\.package\][^\[]*?\r?\nversion\s*=\s*'+$q+')([^'+$q+']+)('+$q+')'); if(-not $re.IsMatch($t)){exit 1}; $nv=$env:NEW_VER; $o=$re.Replace($t,{param($m)$m.Groups[1].Value+$nv+$m.Groups[3].Value},1); $o=$o.Replace([string][char]13+[char]10,[string][char]10); [IO.File]::WriteAllText($p,$o,(New-Object System.Text.UTF8Encoding($false)))"
if errorlevel 1 (
    echo [LOI] Khong cap nhat duoc version trong Cargo.toml.
    goto :fail
)
set "CARGO_MODIFIED=1"

:step_test
if "%RUN_TEST%"=="0" goto :step_build
echo.
echo [2/6] Dang chay cargo test --workspace...
cargo test --workspace
if errorlevel 1 (
    echo [LOI] cargo test that bai! Da dung lai truoc khi push.
    goto :fail
)

:step_build
if "%RUN_BUILD%"=="0" goto :step_sync_lock
echo.
echo [3/6] Dang build ban release x64 ^(cargo build --release -p smooth-shell^)...
cargo build --release -p smooth-shell
if errorlevel 1 (
    echo [LOI] Build release that bai! Da dung lai truoc khi push.
    goto :fail
)

set "BUILT_VER="
for /f "usebackq delims=" %%i in (`%PS_EXE% -NoProfile -InputFormat None -ExecutionPolicy Bypass -Command "$psi=New-Object System.Diagnostics.ProcessStartInfo((Resolve-Path 'target\release\smooth.exe').Path,'--version'); $psi.RedirectStandardOutput=$true; $psi.UseShellExecute=$false; $p=[Diagnostics.Process]::Start($psi); $o=$p.StandardOutput.ReadToEnd().Trim(); $p.WaitForExit(); Write-Output $o" ^<nul`) do set "BUILT_VER=%%i"
if not "%BUILT_VER%"=="Smooth U %NEW_VER%" (
    echo [LOI] Version file build khong khop! Nhan duoc: "%BUILT_VER%", mong doi: "Smooth U %NEW_VER%".
    goto :fail
)
echo [OK] Xac minh version: %BUILT_VER%

echo.
echo [4/6] Dang dong goi out\Smooth-U.exe va out\Smooth-U-x64.zip...
if exist "out\Smooth-U-x64.zip" del /f /q "out\Smooth-U-x64.zip"
if "%IS_PWSH%"=="1" goto :pack_pwsh
powershell -NoProfile -InputFormat None -ExecutionPolicy Bypass -Command "Add-Type -AssemblyName System.IO.Compression.FileSystem; & '.\scripts\package.ps1'"
if errorlevel 1 goto :pack_fail
goto :step_git

:pack_pwsh
pwsh -NoProfile -InputFormat None -ExecutionPolicy Bypass -File "scripts\package.ps1"
if errorlevel 1 goto :pack_fail
goto :step_git

:pack_fail
echo [LOI] Dong goi scripts\package.ps1 that bai!
goto :fail

:step_sync_lock
if "%VER_CHANGED%"=="0" goto :step_git
echo.
echo [3/6] Dang dong bo Cargo.lock voi version moi...
cargo metadata --format-version 1 >nul
if errorlevel 1 (
    echo [LOI] Khong dong bo duoc Cargo.lock.
    goto :fail
)

:step_git
if "%MODE%"=="BUILD_ONLY" goto :done

echo.
echo [5/6] Dang commit va push len Git...
set "HAS_CHANGES="
for /f "usebackq delims=" %%i in (`git status --porcelain`) do set "HAS_CHANGES=1"
if not defined HAS_CHANGES goto :git_skip_commit

git add -A
if errorlevel 1 (
    echo [LOI] git add that bai.
    goto :fail
)
%PS_EXE% -NoProfile -InputFormat None -ExecutionPolicy Bypass -Command "& git commit -m $env:COMMIT_MSG; exit $LASTEXITCODE"
if errorlevel 1 (
    echo [LOI] git commit that bai.
    goto :fail
)
goto :git_push_branch

:git_skip_commit
echo [Git] Khong co thay doi moi de commit, tien hanh push nhanh.

:git_push_branch
echo [Git] Dang push nhanh '%BRANCH%' len origin...
git push -u origin "%BRANCH%"
if errorlevel 1 (
    echo [LOI] git push nhanh '%BRANCH%' that bai!
    goto :fail
)

if not defined TAG goto :done

if "%MODE%"=="RELEASE" set "TAG_MSG=Smooth U %NEW_VER%"
if "%MODE%"=="PRERELEASE" set "TAG_MSG=Smooth U %NEW_VER% (Pre-release)"
echo [Git] Dang tao tag '%TAG%'...
%PS_EXE% -NoProfile -InputFormat None -ExecutionPolicy Bypass -Command "& git tag -a $env:TAG -m $env:TAG_MSG; exit $LASTEXITCODE"
if errorlevel 1 (
    echo [LOI] Khong tao duoc tag '%TAG%'.
    goto :fail
)
echo [Git] Dang push tag '%TAG%' len origin...
git push origin "%TAG%"
if errorlevel 1 (
    echo [LOI] Push tag '%TAG%' that bai!
    echo       Neu muon xoa tag cuc bo, chay: git tag -d %TAG%
    goto :fail
)

echo.
echo [6/6] Dang tao GitHub Release va upload ban x64 tu may len GitHub...
set "PRE_FLAG="
if "%MODE%"=="PRERELEASE" set "PRE_FLAG=-Prerelease"
%PS_EXE% -NoProfile -InputFormat None -ExecutionPolicy Bypass -File "scripts\upload-release.ps1" -Repo "%REPO_SLUG%" -Tag "%TAG%" -Version "%NEW_VER%" %PRE_FLAG%
if errorlevel 1 (
    echo [LOI] Upload len GitHub Release that bai! Tag '%TAG%' da duoc push.
    echo       De thu upload lai khong can build lai, chay:
    echo       %PS_EXE% -NoProfile -ExecutionPolicy Bypass -File "scripts\upload-release.ps1" -Repo "%REPO_SLUG%" -Tag "%TAG%" -Version "%NEW_VER%" %PRE_FLAG%
    goto :fail
)

:done
echo.
echo ============================================================
echo   HOAN TAT THANH CONG!
echo ============================================================
if "%RUN_BUILD%"=="1" echo   File build : %CD%\out\Smooth-U.exe
if "%RUN_BUILD%"=="1" echo   File zip   : %CD%\out\Smooth-U-x64.zip
if not "%MODE%"=="BUILD_ONLY" echo   Nhanh push : %BRANCH%
if defined TAG echo   Tag da tao : %TAG% ^(%MODE_LABEL%^)
if defined TAG echo   Upload x64 : Da upload truc tiep Smooth-U.exe, Smooth-U-x64.zip, LICENSE, SHA256SUMS.txt
if defined TAG echo   Build arm64: GitHub Actions dang tu dong build arm64 va bo sung vao cung Release.
if not "%MODE%"=="BUILD_ONLY" if defined REPO_WEB echo   Actions    : %REPO_WEB%/actions
if defined TAG if defined REPO_WEB echo   Release    : %REPO_WEB%/releases/tag/%TAG%
echo ============================================================
echo.
pause
exit /b 0

:validate_version
set "VAL_STATUS=ERR"
set "VAL_DATA=Version khong hop le."
for /f "usebackq tokens=1,2 delims=|" %%a in (`%PS_EXE% -NoProfile -InputFormat None -ExecutionPolicy Bypass -Command "$s=($env:RAW_VER).Trim(); if($s -match '^[vV](.+)$'){$s=$Matches[1].Trim()}; $b='^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$'; $p='^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)-(?:0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*)(?:\.(?:0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*))*$'; if($env:VER_KIND -eq 'release'){if($s -match $b){'OK|'+$s}else{'ERR|Release chinh thuc chi chap nhan dang X.Y.Z (vi du: 0.6.4).'}} elseif($env:VER_KIND -eq 'prerelease'){if($s -match $p){'OK|'+$s}elseif($s -match $b){'NEED_SUFFIX|'+$s}else{'ERR|Pre-release phai co dang X.Y.Z-hau.to (vi du: 0.6.4-beta.1, 0.6.4-rc.1).'}} else {if($s -match $b -or $s -match $p){'OK|'+$s}else{'ERR|Version khong hop le. Dung dinh dang X.Y.Z hoac X.Y.Z-beta.1.'}}" ^<nul`) do (
    set "VAL_STATUS=%%a"
    set "VAL_DATA=%%b"
)
exit /b 0

:cancel
echo.
echo Da huy thao tac. Khong co thay doi nao duoc thuc hien.
echo.
pause
exit /b 0

:fail
echo.
echo ============================================================
echo   THAO TAC THAT BAI! Vui long kiem tra thong bao loi o tren.
if "%CARGO_MODIFIED%"=="1" echo   Luu y: Cargo.toml da duoc doi version sang %NEW_VER% truoc khi loi.
echo ============================================================
echo.
pause
exit /b 1
