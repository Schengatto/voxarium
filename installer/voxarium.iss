; Installer for Windows. Built by .github/scripts/installer.sh with Inno Setup 6.
; Version: the version of the package. Folder: where the files of the package are. Out: where to write the installer.
; It installs for the current user only, without administrator rights, so that Voxarium can update itself.

#define Id "6B1D0E52-5C2F-4B0E-9C57-0E6F2A7C9D41"
#define Exe "voxarium.exe"

[Setup]
AppId={{{#Id}}
AppName=Voxarium
AppVersion={#Version}
AppVerName=Voxarium {#Version}
AppPublisher=Enrico Schintu
AppPublisherURL=https://enricoschintu.com
AppSupportURL=https://github.com/Schengatto/voxarium/issues
AppUpdatesURL=https://github.com/Schengatto/voxarium/releases
AppCopyright=Copyright (c) 2026 Enrico Schintu
VersionInfoVersion={#Version}
DefaultDirName={localappdata}\Programs\Voxarium
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
DisableDirPage=auto
DisableWelcomePage=no
LicenseFile={#Folder}\TERMS.txt
SetupIconFile=..\risorse\icona.ico
UninstallDisplayIcon={app}\{#Exe}
UninstallDisplayName=Voxarium
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
CloseApplications=no
OutputDir={#Out}
OutputBaseFilename=voxarium-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
WizardImageFile=wizard.bmp
WizardSmallImageFile=small.bmp
SetupLogging=yes

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "it"; MessagesFile: "compiler:Languages\Italian.isl"

[CustomMessages]
en.SameVersion=Voxarium %1 is already installed, the same version as this installer.%n%nDo you want to install it again over the existing one? Your voices, projects and settings stay as they are.
it.SameVersion=Voxarium %1 è già installato, nella stessa versione di questo installer.%n%nVuoi sovrascriverlo? Voci, progetti e impostazioni restano come sono.
en.Upgrade=Voxarium %1 is installed. This installer contains version %2.%n%nDo you want to upgrade? Your voices, projects and settings stay as they are.
it.Upgrade=È installato Voxarium %1. Questo installer contiene la versione %2.%n%nVuoi aggiornare? Voci, progetti e impostazioni restano come sono.
en.Newer=Voxarium %1 is installed, which is newer than this installer (%2).%n%nGoing back is not recommended: the older version may be unable to open your data. Do you want to do it anyway?
it.Newer=È installato Voxarium %1, più recente di questo installer (%2).%n%nTornare indietro è sconsigliato: la versione vecchia potrebbe non riuscire ad aprire i tuoi dati. Vuoi farlo comunque?
en.Stopping=Stopping the background service...
it.Stopping=Fermo il servizio in sottofondo...
en.InUse=The installed Voxarium can't be replaced. Close it and the agents that use it, then try again.
it.InUse=Non riesco a sostituire il Voxarium installato. Chiudilo, insieme agli agenti che lo usano, e riprova.
en.DeleteData=Do you also want to delete your voices, projects, settings and downloaded models?%n%nThey can't be recovered. Choose No to keep them for a future installation.
it.DeleteData=Vuoi cancellare anche voci, progetti, impostazioni e modelli scaricati?%n%nNon si possono recuperare. Scegli No per conservarli per una futura installazione.

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Folder}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{autoprograms}\Voxarium"; Filename: "{app}\{#Exe}"
Name: "{autodesktop}\Voxarium"; Filename: "{app}\{#Exe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#Exe}"; Description: "{cm:LaunchProgram,Voxarium}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\voxarium-old-*.exe"

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

function KeyName: String;
begin
  Result := 'Software\Microsoft\Windows\CurrentVersion\Uninstall\' + '{' + '{#Id}' + '}_is1';
end;

{ The version comes from the program itself: Voxarium can update on its own after it was installed. }
function Installed(var Folder: String; var Version: Int64): Boolean;
begin
  Result := RegQueryStringValue(HKCU, KeyName, 'InstallLocation', Folder)
    and FileExists(AddBackslash(Folder) + '{#Exe}')
    and GetPackedVersion(AddBackslash(Folder) + '{#Exe}', Version);
end;

function Short(Version: Int64): String;
var
  A, B, C, D: Word;
begin
  UnpackVersionComponents(Version, A, B, C, D);
  Result := Format('%d.%d.%d', [A, B, C]);
end;

procedure Stop(Folder: String);
var
  Code: Integer;
begin
  Exec(AddBackslash(Folder) + '{#Exe}', 'stop', '', SW_HIDE, ewWaitUntilTerminated, Code);
end;

function InitializeSetup: Boolean;
var
  Folder, Old, New: String;
  Before, Now: Int64;
  Order: Integer;
begin
  Result := True;
  if not Installed(Folder, Before) then begin
    Log('Installed version: none');
    exit;
  end;
  StrToVersion('{#Version}', Now);
  Order := ComparePackedVersion(Before, Now);
  Old := Short(Before);
  New := Short(Now);
  Log('Installed version: ' + Old + ', this installer: ' + New);
  { Without windows, as companies install programs, reinstalling and upgrading go on, and going back does not. }
  if Order = 0 then
    Result := SuppressibleMsgBox(FmtMessage(CustomMessage('SameVersion'), [Old]), mbConfirmation, MB_YESNO, IDYES) = IDYES
  else if Order < 0 then
    Result := SuppressibleMsgBox(FmtMessage(CustomMessage('Upgrade'), [Old, New]), mbConfirmation, MB_YESNO, IDYES) = IDYES
  else
    Result := SuppressibleMsgBox(FmtMessage(CustomMessage('Newer'), [Old, New]), mbError, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES;
end;

{ Agents can keep the program open for days. Windows does not let it be overwritten, but it can be renamed: Voxarium deletes it later. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Target, Aside: String;
  N: Integer;
begin
  Result := '';
  Target := ExpandConstant('{app}\{#Exe}');
  if not FileExists(Target) then
    exit;
  WizardForm.PreparingLabel.Caption := CustomMessage('Stopping');
  Stop(ExpandConstant('{app}'));
  for N := 1 to 50 do begin
    Aside := ExpandConstant('{app}\voxarium-old-') + IntToStr(N) + '.exe';
    if (not FileExists(Aside) or DeleteFile(Aside)) and RenameFile(Target, Aside) then begin
      DeleteFile(Aside);
      exit;
    end;
    Sleep(100);
  end;
  Result := CustomMessage('InUse');
end;

procedure CurStepChanged(Step: TSetupStep);
var
  Command: String;
begin
  if Step <> ssPostInstall then
    exit;
  { A copy kept in another folder may be running, or start with the computer: from now on the installed one does. }
  Stop(ExpandConstant('{app}'));
  if RegQueryStringValue(HKCU, RunKey, 'Voxarium', Command) then
    RegWriteStringValue(HKCU, RunKey, 'Voxarium', '"' + ExpandConstant('{app}\{#Exe}') + '" daemon');
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Data, Command: String;
begin
  if Step = usUninstall then begin
    Stop(ExpandConstant('{app}'));
    if RegQueryStringValue(HKCU, RunKey, 'Voxarium', Command) and (Pos(Lowercase(ExpandConstant('{app}')), Lowercase(Command)) > 0) then
      RegDeleteValue(HKCU, RunKey, 'Voxarium');
  end;
  if Step = usPostUninstall then begin
    Data := ExpandConstant('{localappdata}\Voxarium');
    if DirExists(Data) and (SuppressibleMsgBox(CustomMessage('DeleteData'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES) then
      DelTree(Data, True, True, True);
  end;
end;
