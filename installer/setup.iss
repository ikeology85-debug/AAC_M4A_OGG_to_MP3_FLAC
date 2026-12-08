; Установщик AAC_M4A_OGG_to_MP3_FLAC (Inno Setup 6)
; Сборка:  ISCC.exe installer\setup.iss
; Результат: installer\output\AAC_M4A_OGG_to_MP3_FLAC-Setup-<version>.exe

#define MyAppName "AAC_M4A_OGG_to_MP3_FLAC"
#define MyAppVersion "0.1.0"
#define MyAppExeName "AAC_M4A_OGG_to_MP3_FLAC.exe"

[Setup]
AppId={{8F4B62E1-9C3A-4D5B-A7E0-2C1D9A6B4F33}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
DefaultDirName={localappdata}\Programs\{#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=output
OutputBaseFilename={#MyAppName}-Setup-{#MyAppVersion}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
UninstallDisplayName={#MyAppName}
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes

[Languages]
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#MyAppName}}"; Flags: nowait postinstall skipifsilent

[Code]
// Перед установкой/удалением закрываем работающий сервис
procedure TerminateApp;
var
  ResultCode: Integer;
begin
  if not Exec('taskkill', '/IM AAC_M4A_OGG_to_MP3_FLAC.exe /F', '', SW_HIDE,
              ewWaitUntilTerminated, ResultCode) then
    Log('taskkill: не удалось завершить процесс (возможно, не запущен)');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  TerminateApp;
  Result := '';
end;

// Ищем ffmpeg.exe во всех каталогах из PATH
function FfmpegFoundOnPath: Boolean;
var
  PathValue, Dir: String;
begin
  Result := False;
  PathValue := ExpandConstant('{env:PATH}');
  while (not Result) and (PathValue <> '') do
  begin
    if Pos(';', PathValue) > 0 then
    begin
      Dir := Copy(PathValue, 1, Pos(';', PathValue) - 1);
      PathValue := Copy(PathValue, Pos(';', PathValue) + 1, Length(PathValue));
    end
    else
    begin
      Dir := PathValue;
      PathValue := '';
    end;
    if (Dir <> '') and FileExists(AddBackslash(Dir) + 'ffmpeg.exe') then
      Result := True;
  end;
end;

// После установки: проверяем наличие ffmpeg и предупреждаем, если его нет
procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    if not FfmpegFoundOnPath and (not FileExists(ExpandConstant('D:\GitHub\ffmpeg\bin\ffmpeg.exe'))) then
    begin
      MsgBox('ffmpeg.exe не найден в PATH и не лежит в D:\GitHub\ffmpeg\bin.' + #13#10 + #13#10 +
             'Без него конвертация работать не будет.' + #13#10 +
             'Скачайте ffmpeg (сайт: gyan.dev/ffmpeg/builds) и положите ffmpeg.exe' + #13#10 +
             'в папку установки или в PATH.', mbInformation, MB_OK);
    end;
  end;
end;

// При удалении чистим значение автозапуска, которое приложение
// регистрирует само при старте
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
  begin
    TerminateApp;
    RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run',
                   'AAC_M4A_OGG_to_MP3_FLAC');
  end;
end;