// A Windows Forms window with known controls. Its title says what was used
// last: "<count> <kind> <control>". `expected.txt` lists what needs a label.

namespace Fixture;

static class Program
{
    [STAThread]
    static void Main()
    {
        ApplicationConfiguration.Initialize();
        Application.Run(new Window());
    }
}

sealed class Window : Form
{
    int count;

    public Window()
    {
        Text = "0 none 0";
        StartPosition = FormStartPosition.Manual;
        SetBounds(120, 80, 760, 640);

        // The first one added is the one in front: the covers go first.
        Cover(100, 285, 90, 50);
        Cover(210, 280, 180, 60);

        Button("Save", 20, 40);
        Place(new LinkLabel { Text = "Docs", AutoSize = true }, 150, 46)
            .LinkClicked += (_, _) => Say("left", "Docs");
        Clicked(new CheckBox { Text = "Remember me", AutoSize = true }, 220, 44);
        Clicked(new RadioButton { Text = "Small", AutoSize = true, Checked = true }, 360, 44);
        Clicked(new RadioButton { Text = "Large", AutoSize = true }, 450, 44);

        var country = new ComboBox { DropDownStyle = ComboBoxStyle.DropDownList };
        country.Items.AddRange(["Honduras", "Argentina"]);
        Pressed(country, "Country", 20, 90, 180, 26);
        Pressed(new TextBox(), "Full name", 220, 90, 220, 26);
        Pressed(new TrackBar { Maximum = 10, Value = 5, AutoSize = false }, "Volume", 460, 88, 200, 36);

        var tabs = Place(new TabControl(), 20, 150, 300, 120);
        tabs.TabPages.Add("General");
        tabs.TabPages.Add("Advanced");
        tabs.MouseDown += (_, e) =>
        {
            for (var i = 0; i < tabs.TabCount; i++)
                if (tabs.GetTabRect(i).Contains(e.Location)) Say("left", tabs.TabPages[i].Text);
        };
        var list = Place(new ListBox(), 340, 150, 160, 120);
        list.Items.AddRange(["Apple", "Banana", "Cherry"]);
        list.MouseDown += (_, e) => Say("left", $"{list.Items[list.IndexFromPoint(e.Location)]}");
        var tree = Place(new TreeView(), 520, 150, 180, 120);
        tree.Nodes.Add("Animals").Nodes.Add("Cat");
        tree.Nodes.Add("Plants").Nodes.Add("Fern");
        tree.NodeMouseClick += (_, e) => Say("left", e.Node!.Text);

        Button("Half covered", 20, 290, 160, 40);
        Button("Covered", 220, 290, 160, 40);
        Button("Disabled", 420, 290).Enabled = false;
        Button("Hidden", 560, 290).Visible = false;

        var rows = Panel("Long panel", 20);
        for (var i = 1; i <= 20; i++)
        {
            var row = Button($"Row {i}", 10, 10 + (i - 1) * 60, 120);
            row.Parent = rows;
        }
        var lines = Panel("Short panel", 360);
        for (var i = 1; i <= 20; i++)
            lines.Controls.Add(new Label { Text = $"Line {i}", Left = 10, Top = i * 30 - 20, AutoSize = true });

        Pressed(new NumericUpDown(), "Amount", 20, 490, 120, 26);
        Pressed(new DateTimePicker { ShowUpDown = false }, "When", 160, 490, 240, 26);

        var menu = new MenuStrip();
        AddMenu(menu, "File", "New file", "Open file");
        AddMenu(menu, "Edit", "Copy", "Paste");
        Controls.Add(menu);
        MainMenuStrip = menu;
    }

    void Say(string kind, string control) => Text = $"{++count} {kind} {control}";

    T Place<T>(T control, int x, int y, int width = 0, int height = 0) where T : Control
    {
        control.Location = new Point(x, y);
        if (width > 0) control.Size = new Size(width, height);
        Controls.Add(control);
        return control;
    }

    Button Button(string name, int x, int y, int width = 100, int height = 30)
    {
        var button = Place(new Button { Text = name }, x, y, width, height);
        button.Click += (_, _) => Say("left", name);
        return button;
    }

    void Clicked(Control control, int x, int y) =>
        Place(control, x, y).Click += (_, _) => Say("left", control.Text);

    /// For what is used by pressing it, not by a click of its own. A control
    /// made of others, like a number field, hears them all.
    void Pressed(Control control, string name, int x, int y, int width, int height)
    {
        control.AccessibleName = name;
        Place(control, x, y, width, height).MouseDown += (_, _) => Say("left", name);
        foreach (Control part in control.Controls) part.MouseDown += (_, _) => Say("left", name);
    }

    /// Says so if a click lands here: it was meant for what is underneath.
    void Cover(int x, int y, int width, int height) =>
        Place(new Panel { BackColor = Color.LightSteelBlue }, x, y, width, height)
            .MouseDown += (_, _) => Say("wrong", "Cover");

    Panel Panel(string name, int x)
    {
        var panel = new Panel { AccessibleName = name, AutoScroll = true, BorderStyle = BorderStyle.FixedSingle };
        Place(panel, x, 360, 320, 104).Scroll += (_, _) => Say("scroll", name);
        panel.MouseWheel += (_, _) => Say("scroll", name);
        return panel;
    }

    void AddMenu(MenuStrip menu, string name, params string[] items)
    {
        var top = (ToolStripMenuItem)menu.Items.Add(name);
        top.DropDownOpened += (_, _) => Say("left", name);
        foreach (var item in items) top.DropDownItems.Add(item, null, (_, _) => Say("left", item));
    }
}
