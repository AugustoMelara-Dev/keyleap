{ Taking the program away: what it asks, what it shows and what it leaves, which
  is nothing. Sizes are the ones at 100 %. }

const
  ROOM = 480;
  TALL = 172;
  MARGIN = 32;
  { Where the words start, after the icon. }
  BESIDE = 88;
  ICON = 40;
  WM_SETICON = $0080;

var
  SmallIcon: LongWord;

function ExtractIconEx(File: String; Index: Integer; var Large, Small: LongWord; Count: Cardinal): Cardinal;
external 'ExtractIconExW@shell32.dll stdcall';

{ Windows only lets the program in front choose who comes after it. This one
  hands over to another, which would open behind the rest. $FFFFFFFF is anyone. }
function AllowSetForegroundWindow(Process: Cardinal): BOOL;
external 'AllowSetForegroundWindow@user32.dll stdcall';
function SetForegroundWindow(Window: HWND): BOOL;
external 'SetForegroundWindow@user32.dll stdcall';

{ Our icon in the title bar, taken from this very program. }
procedure ShowInTitle(Window: HWND);
var
  Large: LongWord;
begin
  if SmallIcon = 0 then
    ExtractIconEx(ParamStr(0), 0, Large, SmallIcon, 1);
  if SmallIcon <> 0 then
    PostMessage(Window, WM_SETICON, 0, SmallIcon);
end;

{ And large beside the words. This program carries no files, only text. }
procedure ShowMark(Form: TForm);
var
  Digits, Path: String;
  Bytes: AnsiString;
  Image: TBitmapImage;
  Stream: TFileStream;
  I: Integer;
begin
  Digits := {#Mark};
  SetLength(Bytes, Length(Digits) div 2);
  for I := 1 to Length(Bytes) do
    Bytes[I] := Chr(StrToInt('$' + Copy(Digits, I * 2 - 1, 2)));
  Path := ExpandConstant('{tmp}\mark.png');
  Stream := TFileStream.Create(Path, fmCreate);
  try
    Stream.WriteBuffer(Bytes, Length(Bytes));
  finally
    Stream.Free;
  end;
  Image := TBitmapImage.Create(Form);
  Image.Parent := Form;
  Image.BackColor := clNone;
  Image.Stretch := True;
  Image.SetBounds(ScaleX(MARGIN), ScaleY(32), ScaleX(ICON), ScaleY(ICON));
  Stream := TFileStream.Create(Path, fmOpenRead);
  try
    Image.PngImage.LoadFromStream(Stream);
  finally
    Stream.Free;
  end;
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

{ A title and a line: the window Inno brings is mostly empty. The three
  windows have the same size and the same margin. }
procedure InitializeUninstallProgressForm;
begin
  with UninstallProgressForm do begin
    ClientWidth := ScaleX(ROOM);
    ClientHeight := ScaleY(TALL);
    WizardSmallBitmapImage.Visible := False;
    CancelButton.Visible := False;
    { They follow the window down to nothing. }
    OuterNotebook.SetBounds(0, 0, ClientWidth, ClientHeight);
    { Files go in an instant: a bar would look empty and then gone. }
    InnerNotebook.Visible := False;
    PageNameLabel.SetBounds(ScaleX(BESIDE), ScaleY(28), ClientWidth - ScaleX(BESIDE + MARGIN), ScaleY(32));
    PageNameLabel.Font.Name := 'Segoe UI Semibold';
    PageNameLabel.Font.Height := -ScaleY(20);
    PageDescriptionLabel.SetBounds(ScaleX(BESIDE), ScaleY(64), ClientWidth - ScaleX(BESIDE + MARGIN), ScaleY(24));
    PageDescriptionLabel.Font.Name := 'Segoe UI';
    PageDescriptionLabel.Font.Height := -ScaleY(15);
  end;
  ShowInTitle(UninstallProgressForm.Handle);
  ShowMark(UninstallProgressForm);
end;

{ A question with our words, or only something to say when No is empty. The
  focus starts on what changes nothing. }
function Ask(const Title, Words, Yes, No: String): Boolean;
var
  Form: TSetupForm;
  Line: TNewStaticText;
  Button: TNewButton;
  I, Left: Integer;
begin
  Form := CreateCustomForm(ROOM, TALL, True, True);
  try
    Form.Caption := '{#AppName}';
    Form.Position := poScreenCenter;
    ShowInTitle(Form.Handle);
    { Once it is gone there is a tick where the icon was. }
    if No <> '' then
      ShowMark(Form)
    else begin
      Line := TNewStaticText.Create(Form);
      Line.Parent := Form;
      Line.SetBounds(ScaleX(MARGIN), ScaleY(28), ScaleX(ICON), ScaleY(ICON));
      Line.Font.Name := 'Segoe UI Symbol';
      Line.Font.Height := -ScaleY(32);
      Line.Caption := #$2713;
    end;
    for I := 0 to 1 do begin
      Line := TNewStaticText.Create(Form);
      Line.Parent := Form;
      Line.AutoSize := False;
      Line.WordWrap := True;
      Line.SetBounds(ScaleX(BESIDE), ScaleY(28 + 36 * I), ScaleX(ROOM - BESIDE - MARGIN), ScaleY(36 + 8 * I));
      if I = 0 then begin
        Line.Font.Name := 'Segoe UI Semibold';
        Line.Font.Height := -ScaleY(20);
        Line.Caption := Title;
      end else begin
        Line.Font.Name := 'Segoe UI';
        Line.Font.Height := -ScaleY(15);
        Line.Caption := Words;
      end;
    end;
    Left := BESIDE;
    for I := 0 to 1 do begin
      if (I = 0) and (No = '') then
        Continue;
      Button := TNewButton.Create(Form);
      Button.Parent := Form;
      Button.SetBounds(ScaleX(Left), ScaleY(112), ScaleX(128), ScaleY(36));
      Button.Font.Name := 'Segoe UI';
      Button.Font.Height := -ScaleY(15);
      if I = 0 then begin
        Button.Caption := No;
        Button.ModalResult := mrCancel;
      end else begin
        Button.Caption := Yes;
        Button.ModalResult := mrOk;
      end;
      Button.Default := (I = 0) or (No = '');
      Button.Cancel := Button.Default;
      if Button.Default then
        Form.ActiveControl := Button;
      Left := Left + 140;
    end;
    { Windows shows the dotted lines of the focus once somebody uses Tab. }
    PostMessage(Form.Handle, WM_CHANGEUISTATE, UIS_SET or (UISF_HIDEFOCUS shl 16), 0);
    Result := Form.ShowModal = mrOk;
  finally
    Form.Free;
  end;
end;

{ Inno removes a program from a copy of itself in the temporary folder, and leaves
  that copy for the next installer to clean. We said nothing stays, so a hidden
  command waits for the copy to end and takes it away. }
procedure RemoveOwnCopy;
var
  Mine, Command: String;
  Code: Integer;
begin
  Mine := ExtractFileDir(ParamStr(0));
  if Pos('-uninstall.tmp', Mine) <> Length(Mine) - Length('-uninstall.tmp') + 1 then
    Exit;
  Command := Format('/d /c for /l %%i in (1,1,30) do @(ping -n 2 127.0.0.1 >nul & rd /s /q "%s" 2>nul & if not exist "%s" exit)', [Mine, Mine]);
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
  Code: Integer;
begin
  Result := UninstallSilent;
  if Result then
    Exit;
  if Ask(CustomMessage('Remove'), CustomMessage('RemoveText'), CustomMessage('RemoveYes'), CustomMessage('RemoveNo')) then begin
    AllowSetForegroundWindow($FFFFFFFF);
    Exec(ExpandConstant('{uninstallexe}'), '/SILENT /ASKED', '', SW_SHOW, ewNoWait, Code);
  end;
end;

procedure SayGone;
var
  Words: String;
begin
  Words := CustomMessage('GoneText');
  if DirExists(ExpandConstant('{app}')) then
    Words := FmtMessage(CustomMessage('GoneMost'), [ExpandConstant('{app}')]);
  Ask(CustomMessage('Gone'), Words, CustomMessage('Close'), '');
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step = usUninstall then begin
    if IsAsked then
      SetForegroundWindow(UninstallProgressForm.Handle);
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
