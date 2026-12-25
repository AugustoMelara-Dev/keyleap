; The installer: one page, one button. Inno Setup 6.7 or later.
;
;   ISCC /DLook=<folder of the packaging tool> /DX64=<folder> /DArm64=<folder> setup.iss
;
; X64 and Arm64 hold what build.ps1 gathered; either can be left out. One
; file serves both, so nobody has to know which processor they have. The second
; one adds 0.15 MB to 3.4.

#ifndef Look
  #error Say where the pictures are: /DLook=folder
#endif
#include Look + "\facts.iss"

#define Resident LowerCase(AppName) + ".exe"
#define Settings LowerCase(AppName) + "-settings.exe"
#define RunKey "Software\Microsoft\Windows\CurrentVersion\Run"
#define ApprovedKey "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
#define NoticeKey "Software\Microsoft\Windows\CurrentVersion\RunNotification"

#define AppGuid "{6A0B0F5E-6C1D-4C39-9C2B-7B5B3C1E5D27}"

[Setup]
; Never changes, not even with the name: an upgrade finds the old one by it.
AppId={{#AppGuid}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName}
AppPublisher={#AppName}
VersionInfoVersion={#AppVersion}
UninstallDisplayIcon={app}\{#Resident}
OutputBaseFilename={#AppName}-{#AppVersion}-setup
SetupMutex={#AppName}Setup

; Only for this person, so Windows asks for nothing.
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#AppName}
MinVersion=10.0.17763
#if defined(X64) && defined(Arm64)
ArchitecturesAllowed=x64compatible or arm64
ArchitecturesInstallIn64BitMode=x64compatible or arm64
#elif defined(Arm64)
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif
Compression=lzma2/max
SolidCompression=yes

; The app chooses its language by region, so the installer does too.
LanguageDetectionMethod=locale
ShowLanguageDialog=no

DisableWelcomePage=no
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableFinishedPage=yes
; The code below closes ours without asking.
CloseApplications=no

SetupIconFile={#Look}\icon.ico
WizardStyle=modern dynamic hidebevels
WizardBackColor={#Background_light}
WizardBackColorDynamicDark={#Background_dark}
WizardImageFile=
WizardSmallImageFile=

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Messages]
en.SetupWindowTitle=%1
es.SetupWindowTitle=%1
en.UninstallAppTitle={#AppName}
es.UninstallAppTitle={#AppName}
en.UninstallAppFullTitle=%1
es.UninstallAppFullTitle=%1
en.WizardUninstalling=Removing {#AppName}
es.WizardUninstalling=Quitando {#AppName}
en.StatusUninstalling=
es.StatusUninstalling=
en.UninstallStatusLabel=It takes a few seconds.
es.UninstallStatusLabel=Tarda unos segundos.

[CustomMessages]
en.Title=Click anything from the keyboard
es.Title=Hacé clic en todo desde el teclado
en.How=Press a shortcut and labels appear. Type the letters and it clicks.
es.How=Apretás un atajo y aparecen etiquetas. Escribís las letras y hace clic.
en.Install=Install
es.Install=Instalar
en.Update=Update
es.Update=Actualizar
en.NewTitle=A new version is ready
es.NewTitle=Hay una versión nueva
en.NewVersion=From %1 to %2.
es.NewVersion=De la %1 a la %2.
en.NewHow=Your shortcuts and settings stay.
es.NewHow=Tus atajos y ajustes quedan igual.
en.OrPress=or press {#Copy(AppName, 1, 1)}
es.OrPress=o apretá la {#Copy(AppName, 1, 1)}
en.StartMenu=Add to the Start menu
es.StartMenu=Agregar al menú Inicio
en.JustYou=Just for you, no administrator needed.
es.JustYou=Solo para vos, sin pedir administrador.
en.Remove=Remove {#AppName}?
es.Remove=¿Quitar {#AppName}?
en.RemoveText=Your shortcuts and settings go with it.
es.RemoveText=También se borran tus atajos y ajustes.
en.RemoveYes=Remove
es.RemoveYes=Quitar
en.RemoveNo=Keep it
es.RemoveNo=Conservar
en.Gone={#AppName} is gone
es.Gone={#AppName} ya no está
en.GoneText=Nothing was left behind.
es.GoneText=No quedó nada.
en.GoneMost=Some files were in use. Delete this folder by hand: %1
es.GoneMost=Había archivos en uso. Borrá esta carpeta a mano: %1
en.Close=Close
es.Close=Cerrar
en.Installing=Installing...
es.Installing=Instalando...
en.StillOpen=%1 is still open. Close it from its icon next to the clock and try again.
es.StillOpen=%1 sigue abierto. Cerralo desde su ícono junto al reloj y probá de nuevo.

[Files]
#ifdef X64
Source: "{#X64}\*"; DestDir: "{app}"; Check: not IsArm64; Flags: ignoreversion recursesubdirs
#endif
#ifdef Arm64
Source: "{#Arm64}\*"; DestDir: "{app}"; Check: IsArm64; Flags: ignoreversion recursesubdirs
#endif
Source: "{#Look}\window-*.png"; Flags: dontcopy
Source: "{#Look}\key-*.png"; Flags: dontcopy

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#Resident}"; Check: WantsStartMenu

[Registry]
; The app writes the first one, and Windows the others on its behalf. Here only to take them away.
Root: HKCU; Subkey: "{#RunKey}"; ValueType: none; ValueName: "{#AppName}"; Flags: dontcreatekey uninsdeletevalue
Root: HKCU; Subkey: "{#ApprovedKey}"; ValueType: none; ValueName: "{#AppName}"; Flags: dontcreatekey uninsdeletevalue
Root: HKCU; Subkey: "{#NoticeKey}"; ValueType: none; ValueName: "StartupTNoti{#AppName}"; Flags: dontcreatekey uninsdeletevalue

[Run]
Filename: "{app}\{#Resident}"; Flags: nowait; Check: ShouldStart

[UninstallDelete]
Type: filesandordirs; Name: "{userappdata}\{#AppName}"
Type: dirifempty; Name: "{app}"

[Code]
#include "close.pas"
#include "page.pas"
#include "remove.pas"
