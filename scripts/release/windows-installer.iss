; The Windows installer of SkillStar, compiled by windows-installer.ps1 with
; Inno Setup 6 (ISCC.exe), which passes AppVersion, Binary, Icon, LicenseFile
; and OutputBase as preprocessor defines.
;
; The shape is nsh's own (`nsh package --target windows`, nsh-cli's
; windows.rs): a per-user install without elevation in
; %LOCALAPPDATA%\Programs\SkillStar, a Start menu shortcut carrying the app id,
; an Installed apps entry, and an upgrade that closes the running app. The
; asset's name is what the About page's upgrade card looks for: ss-core's
; infra/release_check.rs names the same template, and a test there keeps the
; two in step. Change the name here and there together.

#ifndef AppVersion
  #error AppVersion is not defined: compile through scripts/release/windows-installer.ps1
#endif
#ifndef Binary
  #error Binary is not defined: compile through scripts/release/windows-installer.ps1
#endif

#define AppId "dev.skillstar.gui"
#define AppName "SkillStar"
#define AppExe "skillstar.exe"
#define Publisher "xxww0098"
#define Homepage "https://github.com/xxww0098/SkillStar"

[Setup]
AppId={#AppId}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#Publisher}
AppPublisherURL={#Homepage}
AppSupportURL={#Homepage}
VersionInfoVersion={#AppVersion}
VersionInfoCompany={#Publisher}
VersionInfoDescription={#AppName} installer
VersionInfoProductName={#AppName}
VersionInfoProductVersion={#AppVersion}
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableDirPage=auto
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
; The installer's own icon, and the licence the wizard shows.
SetupIconFile={#Icon}
LicenseFile={#LicenseFile}
OutputBaseFilename={#OutputBase}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
; For the current user, in the user's own folders: no UAC prompt.
PrivilegesRequired=lowest
UsedUserAreasWarning=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; The lowest Windows nsh's runtime runs on.
MinVersion=10.0.17763
; SkillStar stays resident with its window hidden, so a close request does not
; end it. An upgrade that finds it running closes it for the user after
; asking (Restart Manager, forced where the app does not go by itself).
CloseApplications=force

[Tasks]
Name: "addtopath"; Description: "{cm:AddToPath}"; GroupDescription: "{cm:CommandLineGroup}"

[Files]
Source: "{#Binary}"; DestDir: "{app}"; DestName: "{#AppExe}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; AppUserModelID: "{#AppId}"

[Registry]
; The CLI ("skillstar <command>") from any terminal: the install directory goes
; last in the user's PATH. The new value is read back from the registry, not
; from this process's environment, so a REG_EXPAND_SZ PATH keeps its %variables%
; unexpanded and its type (preservestringtype). Inno tells Windows the
; environment changed; the uninstaller takes the directory out again ([Code]).
Root: HKCU; Subkey: "Environment"; ValueType: expandsz; ValueName: "Path"; ValueData: "{code:UserPath|{app}}"; Flags: preservestringtype; Tasks: addtopath

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[CustomMessages]
; Not prefixed with a language: there is no [Languages] section, and a
; prefixed name ("english.AddToPath") is an unknown language to the compiler.
CommandLineGroup=Command line:
AddToPath=Add SkillStar to the user PATH, so that "skillstar" runs from any terminal

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  // Where nsh registers the app's notifications: its AppUserModelID, and the
  // COM class that hears a toast's press (nsh-core notifications.rs,
  // windows_registry, both named by the app id). Left behind, Settings keeps
  // listing the app and an old toast starts the removed executable.
  NotificationAppKey = 'Software\Classes\AppUserModelId\dev.skillstar.gui';
  NotificationClassKey = 'Software\Classes\CLSID\{85A19CC3-1554-42B0-865A-2B924F0B077F}';

{ The user's PATH with Dir added at the end, or as it is when Dir is in it
  already (an upgrade). }
function UserPath(Dir: String): String;
var
  Paths, Entries, Entry: String;
  Semicolon: Integer;
begin
  if not RegQueryStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', Paths) then
    Paths := '';
  Result := Paths;
  Entries := Paths + ';';
  while Entries <> '' do
  begin
    Semicolon := Pos(';', Entries);
    Entry := Copy(Entries, 1, Semicolon - 1);
    Delete(Entries, 1, Semicolon);
    if CompareText(Entry, Dir) = 0 then
      Exit;
  end;
  if (Result <> '') and (Result[Length(Result)] <> ';') then
    Result := Result + ';';
  Result := Result + Dir;
end;

{ The executable a command line names: in quotes, or up to its first space. }
function ProgramOf(Command: String): String;
var
  Quote, Space: Integer;
begin
  Result := Trim(Command);
  if Copy(Result, 1, 1) = '"' then
  begin
    Delete(Result, 1, 1);
    Quote := Pos('"', Result);
    if Quote > 0 then
      Result := Copy(Result, 1, Quote - 1);
  end
  else
  begin
    Space := Pos(' ', Result);
    if Space > 0 then
      Result := Copy(Result, 1, Space - 1);
  end;
  StringChangeEx(Result, '/', '\', True);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Command, Dir, Paths, Wrapped: String;
  At: Integer;
begin
  if CurUninstallStep <> usUninstall then
    Exit;
  Dir := ExpandConstant('{app}');
  RegDeleteKeyIncludingSubkeys(HKEY_CURRENT_USER, NotificationClassKey);
  RegDeleteKeyIncludingSubkeys(HKEY_CURRENT_USER, NotificationAppKey);
  // The login item (nsh's login_item.rs) goes with the app, but only when it
  // starts this installation's executable: a copy kept elsewhere keeps its own.
  if RegQueryStringValue(HKEY_CURRENT_USER, RunKey, '{#AppId}', Command) then
    if CompareText(ProgramOf(Command), Dir + '\{#AppExe}') = 0 then
      RegDeleteValue(HKEY_CURRENT_USER, RunKey, '{#AppId}');
  // The install directory out of the user's PATH.
  if RegQueryStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', Paths) then
  begin
    Wrapped := ';' + Paths + ';';
    At := Pos(';' + Dir + ';', Wrapped);
    if At > 0 then
    begin
      Delete(Wrapped, At, Length(Dir) + 1);
      RegWriteStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', Copy(Wrapped, 2, Length(Wrapped)));
    end;
  end;
end;
