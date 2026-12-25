// A WPF window with known controls. Its title says what was used last:
// "<count> <kind> <control>". `expected.txt` lists what needs a label.

using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Documents;
using System.Windows.Input;
using System.Windows.Media;

namespace Fixture;

static class Program
{
    [STAThread]
    static void Main() => new Application().Run(new MainWindow());
}

sealed class MainWindow : Window
{
    readonly Canvas canvas = new();
    int count;

    public MainWindow()
    {
        Title = "0 none 0";
        (Left, Top, Width, Height) = (120, 80, 760, 640);
        Content = canvas;

        var menu = new Menu { Width = 740 };
        Menu(menu, "File", "New file", "Open file");
        Menu(menu, "Edit", "Copy", "Paste");
        Place(menu, 0, 0);

        Button("Save", 20, 40);
        var link = new Hyperlink(new Run("Docs"));
        link.Click += (_, _) => Say("left", "Docs");
        Place(new TextBlock(link), 150, 46);
        Clicked(new CheckBox { Content = "Remember me" }, 220, 46);
        Clicked(new RadioButton { Content = "Small", IsChecked = true }, 360, 46);
        Clicked(new RadioButton { Content = "Large" }, 450, 46);

        var country = new ComboBox { ItemsSource = new[] { "Honduras", "Argentina" }, SelectedIndex = 0 };
        Pressed(country, "Country", 20, 90, 180, 26);
        Pressed(new TextBox(), "Full name", 220, 90, 220, 26);
        Pressed(new Slider { Maximum = 10, Value = 5 }, "Volume", 460, 90, 200, 26);

        var tabs = Place(new TabControl(), 20, 150, 300, 120);
        foreach (var name in new[] { "General", "Advanced" })
            tabs.Items.Add(Said(new TabItem { Header = name }, name));
        var list = Place(new ListBox(), 340, 150, 160, 120);
        foreach (var name in new[] { "Apple", "Banana", "Cherry" })
            list.Items.Add(Said(new ListBoxItem { Content = name }, name));
        var tree = Place(new TreeView(), 520, 150, 180, 120);
        foreach (var name in new[] { "Animals", "Plants" })
            tree.Items.Add(Said(new TreeViewItem { Header = name, Items = { "Leaf" } }, name));

        Button("Half covered", 20, 290, 160, 40);
        Button("Covered", 220, 290, 160, 40);
        Button("Disabled", 420, 290).IsEnabled = false;
        Button("Hidden", 560, 290).Visibility = Visibility.Hidden;
        Cover(100, 285, 90, 50);
        Cover(210, 280, 180, 60);

        var rows = Panel("Long panel", 20);
        var lines = Panel("Short panel", 360);
        for (var i = 1; i <= 20; i++)
        {
            var row = new Button
            {
                Content = $"Row {i}", Width = 120, Height = 30, Margin = new Thickness(10, 10, 10, 20),
                HorizontalAlignment = HorizontalAlignment.Left,
            };
            row.Click += (_, _) => Say("left", $"{row.Content}");
            rows.Children.Add(row);
            lines.Children.Add(new TextBlock { Text = $"Line {i}", Margin = new Thickness(10, 7, 10, 7) });
        }

        Clicked(new ToggleButton { Content = "Bold", Width = 80, Height = 28 }, 20, 490);
        var more = new Expander { Header = "More options", Content = new TextBlock { Text = "Nothing else" } };
        more.Expanded += (_, _) => Say("left", "More options");
        Place(more, 120, 492);

        // A hint that shows up with the focus and pushes the rest down. Not with
        // the mouse: the box would leave before the button comes up.
        var ticks = Place(new StackPanel(), 360, 484, 160);
        var hint = new TextBlock { Text = "Saved at once", Height = 18, Visibility = Visibility.Collapsed };
        ticks.Children.Add(hint);
        ticks.GotFocus += (_, _) =>
        {
            if (Mouse.LeftButton == MouseButtonState.Released) hint.Visibility = Visibility.Visible;
        };
        ticks.LostFocus += (_, _) => hint.Visibility = Visibility.Collapsed;
        foreach (var name in new[] { "Tick 1", "Tick 2" })
        {
            var tick = new CheckBox { Content = name, Height = 18 };
            tick.Click += (_, _) => Say("left", name);
            ticks.Children.Add(tick);
        }
    }

    void Say(string kind, string control) => Title = $"{++count} {kind} {control}";

    T Place<T>(T element, double x, double y, double width = double.NaN, double height = double.NaN)
        where T : FrameworkElement
    {
        Canvas.SetLeft(element, x);
        Canvas.SetTop(element, y);
        (element.Width, element.Height) = (double.IsNaN(width) ? element.Width : width,
            double.IsNaN(height) ? element.Height : height);
        canvas.Children.Add(element);
        return element;
    }

    Button Button(string name, double x, double y, double width = 100, double height = 30)
    {
        var button = Place(new Button { Content = name }, x, y, width, height);
        button.Click += (_, _) => Say("left", name);
        return button;
    }

    void Clicked(ButtonBase button, double x, double y) =>
        Place(button, x, y).Click += (_, _) => Say("left", $"{button.Content}");

    /// For what is used by pressing it, not by a click of its own.
    T Said<T>(T element, string name) where T : UIElement
    {
        element.PreviewMouseLeftButtonDown += (_, _) => Say("left", name);
        return element;
    }

    void Pressed<T>(T element, string name, double x, double y, double width, double height)
        where T : FrameworkElement
    {
        AutomationProperties.SetName(element, name);
        Place(Said(element, name), x, y, width, height);
    }

    /// Says so if a click lands here: it was meant for what is underneath.
    void Cover(double x, double y, double width, double height) =>
        Place(new Border { Background = Brushes.LightSteelBlue }, x, y, width, height)
            .MouseLeftButtonDown += (_, _) => Say("wrong", "Cover");

    StackPanel Panel(string name, double x)
    {
        var inside = new StackPanel();
        var panel = new ScrollViewer { Content = inside, BorderBrush = Brushes.Gray, BorderThickness = new Thickness(1) };
        AutomationProperties.SetName(panel, name);
        Place(panel, x, 360, 320, 104).ScrollChanged += (_, e) =>
        {
            if (e.VerticalChange != 0) Say("scroll", name);
        };
        return inside;
    }

    void Menu(Menu menu, string name, params string[] items)
    {
        var top = new MenuItem { Header = name };
        top.SubmenuOpened += (_, _) => Say("left", name);
        foreach (var item in items)
        {
            var entry = new MenuItem { Header = item };
            entry.Click += (_, _) => Say("left", item);
            top.Items.Add(entry);
        }
        menu.Items.Add(top);
    }
}
