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

{ Windows remembers whether each icon next to the clock is hidden, by program. }
procedure ForgetTrayIcon;
var
  Names: TArrayOfString;
  Key, Path: String;
  I: Integer;
begin
  Key := 'Control Panel\NotifyIconSettings';
  if RegGetSubkeyNames(HKCU, Key, Names) then
    for I := 0 to GetArrayLength(Names) - 1 do
      if RegQueryStringValue(HKCU, Key + '\' + Names[I], 'ExecutablePath', Path)
        and (Pos('\{#LowerCase(AppName)}\{#Resident}', Lowercase(Path)) > 0) then
        RegDeleteKeyIncludingSubkeys(HKCU, Key + '\' + Names[I]);
end;

{ A title, a line and the bar: the window Inno brings is mostly empty. }
procedure InitializeUninstallProgressForm;
begin
  with UninstallProgressForm do begin
    WizardSmallBitmapImage.Visible := False;
    CancelButton.Visible := False;
    PageNameLabel.Left := ProgressBar.Left + InnerNotebook.Left;
    PageDescriptionLabel.Left := PageNameLabel.Left;
    PageNameLabel.Top := PageNameLabel.Top + ScaleY(12);
    PageDescriptionLabel.Top := PageDescriptionLabel.Top + ScaleY(14);
    ProgressBar.Top := ScaleY(8);
    ProgressBar.Height := ScaleY(6);
    ClientHeight := ScaleY(112);
    { They follow the window down to nothing. }
    OuterNotebook.SetBounds(0, 0, ClientWidth, ClientHeight);
    InnerNotebook.SetBounds(InnerNotebook.Left, InnerNotebook.Top, InnerNotebook.Width, ScaleY(40));
  end;
end;

{ Inno removes a program from a copy of itself in the temporary folder, and leaves
  that copy for the next installer to clean. We said nothing stays, so a hidden
  command waits for the copy to end and takes it away. }
procedure RemoveOwnCopy;
var
  Copy, Command: String;
  Code: Integer;
begin
  Copy := ExtractFileDir(ParamStr(0));
  if Pos('-uninstall.tmp', Copy) <> Length(Copy) - Length('-uninstall.tmp') + 1 then
    Exit;
  Command := Format('/d /c for /l %%i in (1,1,30) do @(ping -n 2 127.0.0.1 >nul & rd /s /q "%s" 2>nul & if not exist "%s" exit)', [Copy, Copy]);
  Exec(ExpandConstant('{cmd}'), Command, ExpandConstant('{sys}'), SW_HIDE, ewNoWait, Code);
end;

function IsAsked: Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), '/ASKED') = 0 then
      Result := True;
end;

{ Inno asks with Yes and No, and nothing changes that. So we ask with our own
  words, and then start it again without its questions. }
function InitializeUninstall: Boolean;
var
  Labels: TArrayOfString;
  Code: Integer;
begin
  Result := UninstallSilent;
  if Result then
    Exit;
  Labels := [CustomMessage('RemoveYes'), CustomMessage('RemoveNo')];
  if TaskDialogMsgBox(CustomMessage('Remove'), CustomMessage('RemoveText'), mbConfirmation, MB_OKCANCEL, Labels, 0) = IDOK then
    Exec(ExpandConstant('{uninstallexe}'), '/SILENT /ASKED', '', SW_SHOW, ewNoWait, Code);
end;

procedure SayGone;
var
  Labels: TArrayOfString;
  Text: String;
begin
  Text := CustomMessage('GoneText');
  if DirExists(ExpandConstant('{app}')) then
    Text := FmtMessage(CustomMessage('GoneMost'), [ExpandConstant('{app}')]);
  Labels := [CustomMessage('Close')];
  TaskDialogMsgBox(CustomMessage('Gone'), Text, mbConfirmation, MB_OK, Labels, 0);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step = usUninstall then begin
    if not CloseOurs then begin
      SuppressibleMsgBox(StillOpen, mbError, MB_OK, IDOK);
      Abort;
    end;
    ForgetTrayIcon;
  end else if Step = usDone then begin
    if IsAsked then
      SayGone;
    RemoveOwnCopy;
  end;
end;
