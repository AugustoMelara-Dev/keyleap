{ The only page. Our controls sit on the window itself and stay while it
  installs, so nothing jumps. The pages of Inno stay hidden below. Sizes are the
  ones at 100 %. }

const
  WM_CHANGEUISTATE = $0127;
  UIS_SET = 1;
  UISF_HIDEFOCUS = 1;

var
  Heading, How, OrPress, JustYou, Installing: TNewStaticText;
  StartMenu: TNewCheckBox;
  Picture, KeyImage: TBitmapImage;
  KeyPanel, Track, Bar: TPanel;

{ 5 is the inside of a window. }
function GetSysColor(Index: Integer): Cardinal;
external 'GetSysColor@user32.dll stdcall';

function Px(Value: Integer): Integer;
begin
  Result := MulDiv(Value, WizardForm.Font.PixelsPerInch, 96);
end;

function IsUpdate: Boolean;
begin
  Result := WizardForm.PrevAppDir <> '';
end;

{ The one that is here now, or nothing. }
function OldVersion: String;
begin
  Result := '';
  RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#AppGuid}_is1', 'DisplayVersion', Result);
end;

function WantsStartMenu: Boolean;
begin
  Result := StartMenu.Checked;
end;

{ The picture drawn for this screen, or the next larger one made smaller. }
procedure Load(Image: TBitmapImage; const Name: String);
var
  Scales: array of Integer;
  Wanted, I: Integer;
  Theme, Path: String;
  Stream: TFileStream;
begin
  Scales := [100, 125, 150, 175, 200, 250, 300];
  Wanted := Px(100);
  I := 0;
  while (I < GetArrayLength(Scales) - 1) and (Scales[I] < Wanted) do
    I := I + 1;
  Image.BackColor := clNone;
  Theme := 'light';
  if IsDarkInstallMode then
    Theme := 'dark'
  { A contrast theme turns dark mode off, but its window can be black. }
  else if HighContrastActive and (GetSysColor(5) and $FF < $80) then
    Theme := 'contrast';
  Path := Format('%s-%s-%d.png', [Name, Theme, Scales[I]]);
  ExtractTemporaryFile(Path);
  Stream := TFileStream.Create(ExpandConstant('{tmp}\') + Path, fmOpenRead);
  try
    Image.PngImage.LoadFromStream(Stream);
  finally
    Stream.Free;
  end;
  Image.Stretch := Scales[I] <> Wanted;
end;

function Text(const Caption: String; Top, Size: Integer; Quiet: Boolean): TNewStaticText;
begin
  Result := TNewStaticText.Create(WizardForm);
  Result.Parent := WizardForm;
  Result.AutoSize := False;
  Result.WordWrap := True;
  Result.SetBounds(Px(40), Px(Top), Px(264), Px(20));
  Result.Font.Name := 'Segoe UI';
  Result.Font.Height := -Px(Size);
  Result.Caption := Caption;
  { A contrast theme has its own colours and they win. }
  if not HighContrastActive then begin
    { Without the font, which the style would paint its own way. }
    Result.StyleElements := [seClient, seBorder];
    Result.Font.Color := StrToColor('{#Ink_light}');
    if Quiet then
      Result.Font.Color := StrToColor('{#Second_light}');
    if IsDarkInstallMode then begin
      Result.Font.Color := StrToColor('{#Ink_dark}');
      if Quiet then
        Result.Font.Color := StrToColor('{#Second_dark}');
    end;
  end;
  Result.AdjustHeight;
end;

function Strip(Width: Integer; Light, Dark, Contrast: TColor): TPanel;
begin
  Result := TPanel.Create(WizardForm);
  Result.Parent := WizardForm;
  Result.BevelOuter := bvNone;
  Result.ParentBackground := False;
  Result.StyleElements := [];
  Result.SetBounds(Px(40), Px(284), Px(Width), Px(6));
  Result.Color := Light;
  if HighContrastActive then
    Result.Color := Contrast
  else if IsDarkInstallMode then
    Result.Color := Dark;
  Result.Visible := False;
end;

procedure CurInstallProgressChanged(CurProgress, MaxProgress: Integer);
begin
  if MaxProgress > 0 then
    Bar.Width := MulDiv(Track.Width, CurProgress, MaxProgress);
end;

{ The installer already works like the app: the letter on the button presses it. }
procedure PressLetter(Sender: TObject; var Key: Char);
begin
  if (WizardForm.CurPageID = wpWelcome) and (UpperCase(Key) = Copy('{#AppName}', 1, 1)) then begin
    Key := #0;
    WizardForm.NextButton.OnClick(WizardForm.NextButton);
  end;
end;

{ Nothing has been done yet, so leaving needs no question. }
procedure CancelButtonClick(Page: Integer; var Cancel, Confirm: Boolean);
begin
  Confirm := Page <> wpWelcome;
end;

procedure InitializeWizard;
var
  Old: String;
begin
  WizardForm.ClientWidth := Px(640);
  WizardForm.ClientHeight := Px(368);
  WizardForm.KeyPreview := True;
  WizardForm.OnKeyPress := @PressLetter;

  Picture := TBitmapImage.Create(WizardForm);
  Picture.Parent := WizardForm;
  Picture.SetBounds(Px(328), Px(40), Px(272), Px(288));
  Load(Picture, 'window');

  Heading := Text(CustomMessage('Title'), 40, 28, False);
  Heading.Font.Name := 'Segoe UI Semibold';
  Heading.AdjustHeight;
  How := Text(CustomMessage('How'), 0, 15, True);
  How.Top := Heading.Top + Heading.Height + Px(12);

  StartMenu := TNewCheckBox.Create(WizardForm);
  StartMenu.Parent := WizardForm;
  StartMenu.SetBounds(Px(40), Px(222), Px(264), Px(20));
  StartMenu.Font.Name := 'Segoe UI';
  StartMenu.Font.Height := -Px(14);
  StartMenu.Caption := CustomMessage('StartMenu');
  { An update does not ask again: it keeps what was chosen. }
  StartMenu.Checked := not IsUpdate or FileExists(ExpandConstant('{autoprograms}\{#AppName}.lnk'));

  WizardForm.NextButton.Font.Name := 'Segoe UI Semibold';
  WizardForm.NextButton.Font.Height := -Px(15);

  KeyPanel := TPanel.Create(WizardForm);
  KeyPanel.Parent := WizardForm;
  KeyPanel.BevelOuter := bvNone;
  KeyImage := TBitmapImage.Create(WizardForm);
  KeyImage.Parent := KeyPanel;
  KeyImage.SetBounds(0, 0, Px(17), Px(20));
  Load(KeyImage, 'key');

  { The app puts its labels like this: over the corner of the button. }
  KeyPanel.SetBounds(Px(32), Px(248), Px(17), Px(20));

  OrPress := Text(CustomMessage('OrPress'), 267, 14, True);
  OrPress.Left := Px(196);
  OrPress.Width := Px(108);
  JustYou := Text(CustomMessage('JustYou'), 308, 14, True);
  if IsUpdate then begin
    Old := OldVersion;
    Heading.Caption := CustomMessage('NewTitle');
    How.Caption := CustomMessage('NewHow');
    if (Old <> '') and (Old <> '{#AppVersion}') then
      How.Caption := FmtMessage(CustomMessage('NewVersion'), [Old, '{#AppVersion}']) + #13#10 + How.Caption;
    Heading.AdjustHeight;
    How.AdjustHeight;
    { Without the check box, the text goes down to the button. }
    How.Top := Px(232) - How.Height;
    Heading.Top := How.Top - Px(12) - Heading.Height;
    JustYou.Visible := False;
  end;
  Installing := Text(CustomMessage('Installing'), 256, 14, True);
  Installing.Visible := False;
  { The one of Windows is green, a colour that means nothing here. }
  Track := Strip(264, StrToColor('{#Divider_light}'), StrToColor('{#Divider_dark}'), clBtnShadow);
  Bar := Strip(0, StrToColor('{#Ink_light}'), StrToColor('{#Ink_dark}'), clHighlight);
  WizardForm.OuterNotebook.Visible := False;
end;

{ Inno puts its buttons back on every page. }
procedure CurPageChanged(Page: Integer);
var
  Asking: Boolean;
begin
  Asking := Page = wpWelcome;
  { Windows shows the dotted lines of the focus once somebody uses Tab. }
  PostMessage(WizardForm.Handle, WM_CHANGEUISTATE, UIS_SET or (UISF_HIDEFOCUS shl 16), 0);
  { Esc and the X need this button, and they are enough: it stays, out of view. }
  WizardForm.CancelButton.Left := -WizardForm.ClientWidth;
  WizardForm.CancelButton.TabStop := False;
  { Also on pages nobody sees: a silent install walks them by this button. }
  WizardForm.NextButton.Visible := Page <> wpInstalling;
  WizardForm.NextButton.SetBounds(Px(40), Px(256), Px(144), Px(40));
  WizardForm.NextButton.Caption := CustomMessage('Install');
  if IsUpdate then
    WizardForm.NextButton.Caption := CustomMessage('Update');
  KeyPanel.Visible := Asking;
  KeyPanel.BringToFront;
  OrPress.Visible := Asking;
  StartMenu.Visible := Asking and not IsUpdate;
  JustYou.Visible := Asking and not IsUpdate;
  Installing.Visible := not Asking;
  Track.Visible := not Asking;
  Bar.Visible := not Asking;
  Bar.BringToFront;
end;

function NextButtonClick(Page: Integer): Boolean;
begin
  Result := True;
  if (Page = wpWelcome) and not WizardSilent then
    while not CloseOurs do
      if MsgBox(StillOpen, mbError, MB_RETRYCANCEL) <> IDRETRY then begin
        Result := False;
        Break;
      end;
end;
