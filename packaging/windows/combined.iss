[Setup]
AppId={{B1E161A0-15D2-4FBC-84DB-7C6A19EF08BB}
AppName=Buddy
AppVerName=Ravenswatch Buddy {#AppVersion}
AppVersion={#AppVersion}
AppPublisher=Buddy Kit
AppPublisherURL=https://github.com/buddy-kit/mod-ravenswatch
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DefaultDirName={localappdata}\Programs\Buddy Platform
DefaultGroupName=Buddy Platform
DisableProgramGroupPage=yes
SetupIconFile={#SourceDir}\host.ico
UninstallDisplayIcon={app}\buddy.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Files]
Source: "{#SourceDir}\buddy.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\buddy-plugin.zip"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\HostNotices.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "buddy.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Ravenswatch Buddy"; Filename: "{app}\buddy.exe"; Parameters: "--game ravenswatch"; IconFilename: "{app}\buddy.ico"
Name: "{group}\Ravenswatch with Buddy"; Filename: "{app}\buddy.exe"; Parameters: "--bridge --game ravenswatch --launch"; IconFilename: "{app}\buddy.ico"

[Run]
Filename: "{app}\buddy.exe"; Parameters: "--game ravenswatch"; Description: "Open Ravenswatch Buddy"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\buddy.exe"; Parameters: "--shutdown"; Flags: runhidden waituntilterminated skipifdoesntexist

[Code]
procedure CurStepChanged(CurStep: TSetupStep);
var
  Code: Integer;
begin
  if CurStep = ssPostInstall then
    if not Exec(ExpandConstant('{app}\buddy.exe'), '--install-bundled', '', SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0) then
      RaiseException('Could not verify or install Ravenswatch. Close Buddy and run setup again.');
end;
