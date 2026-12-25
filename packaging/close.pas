{ Closing our own programs, for the installer and the uninstaller. }

const
  WM_CLOSE = $0010;

var
  WasRunning: Boolean;

{ Whether nobody is running this program: Windows refuses to write on one that
  is, also in the instant between the end of its window and its own. }
function IsFree(const Path: String): Boolean;
begin
  Result := True;
  if FileExists(Path) then
    try
      TFileStream.Create(Path, fmOpenReadWrite or fmShareExclusive).Free;
    except
      Result := False;
    end;
end;

function Folder: String;
begin
  if IsUninstaller then
    Result := ExpandConstant('{app}')
  else
    Result := WizardDirValue;
end;

function AllClosed: Boolean;
begin
  Result := not CheckForMutexes('Local\{#AppName}Resident')
    and IsFree(Folder + '\{#Resident}')
    and IsFree(Folder + '\{#Settings}');
end;

{ Asks them to close, the way their own menu does, and waits five seconds. }
function CloseOurs: Boolean;
var
  Window: HWND;
  Code, Turn: Integer;
begin
  Window := FindWindowByClassName('{#AppName}Host');
  WasRunning := Window <> 0;
  if WasRunning then
    PostMessage(Window, WM_CLOSE, 0, 0);
  if not IsFree(Folder + '\{#Settings}') then
    Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM {#Settings}', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := AllClosed;
  for Turn := 1 to 50 do begin
    if Result then
      Break;
    Sleep(100);
    Result := AllClosed;
  end;
end;

function StillOpen: String;
begin
  Result := FmtMessage(CustomMessage('StillOpen'), ['{#AppName}']);
end;

{ With the page on screen, the button already did this. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if WizardSilent and not CloseOurs then
    Result := StillOpen;
end;

{ A silent install opens nothing, unless it closed something. }
function ShouldStart: Boolean;
begin
  Result := WasRunning or not WizardSilent;
end;
