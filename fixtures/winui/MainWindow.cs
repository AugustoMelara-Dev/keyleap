// A WinUI 3 window with known controls. Its title says what was used last:
// "<count> <kind> <control>". `expected.txt` lists what needs a label.

using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;

namespace Fixture;

sealed partial class MainWindow : Window
{
    readonly Canvas canvas = new();
    int count;

    public MainWindow()
    {
        Title = "0 none 0";
        Content = canvas;
        AppWindow.MoveAndResize(new Windows.Graphics.RectInt32(120, 80, 800, 680));

        var menu = new MenuBar();
        Menu(menu, "File", "New file", "Open file");
        Menu(menu, "Edit", "Copy", "Paste");
        Place(menu, 0, 0);

        Button("Save", 20, 44);
        Clicked(new HyperlinkButton { Content = "Docs" }, 135, 44);
        Clicked(new CheckBox { Content = "Remember me" }, 220, 44);
        Clicked(new RadioButton { Content = "Small", IsChecked = true, MinWidth = 0 }, 380, 44);
        Clicked(new RadioButton { Content = "Large", MinWidth = 0 }, 480, 44);

        var country = new ComboBox { ItemsSource = new[] { "Honduras", "Argentina" }, SelectedIndex = 0 };
        Pressed(country, "Country", 20, 92, 180, 32);
        Pressed(new TextBox(), "Full name", 220, 92, 220, 32);
        Pressed(new Slider { Maximum = 10, Value = 5 }, "Volume", 460, 92, 200, 32);

        var tabs = Place(new TabView { IsAddTabButtonVisible = false }, 20, 150, 300, 120);
        foreach (var name in new[] { "General", "Advanced" })
            tabs.TabItems.Add(Said(new TabViewItem { Header = name, IsClosable = false }, name));
        var list = Place(new ListView(), 340, 150, 160, 124);
        foreach (var name in new[] { "Apple", "Banana", "Cherry" })
            list.Items.Add(Said(new ListViewItem { Content = name, MinHeight = 36 }, name));
        var tree = Place(new TreeView(), 520, 150, 180, 120);
        foreach (var name in new[] { "Animals", "Plants" })
            tree.RootNodes.Add(new TreeViewNode { Content = name, Children = { new TreeViewNode { Content = "Leaf" } } });
        tree.ItemInvoked += (_, e) => Say("left", $"{((TreeViewNode)e.InvokedItem).Content}");

        Button("Half covered", 20, 290, 160, 40);
        Button("Covered", 220, 290, 160, 40);
        Button("Disabled", 420, 290).IsEnabled = false;
        Button("Hidden", 560, 290).Visibility = Visibility.Collapsed;
        Cover(100, 285, 90, 50);
        Cover(210, 280, 180, 60);

        var rows = Panel("Long panel", 20);
        var lines = Panel("Short panel", 360);
        for (var i = 1; i <= 20; i++)
        {
            var row = new Button { Content = $"Row {i}", Width = 120, Height = 32, Margin = new Thickness(10, 8, 10, 20) };
            row.Click += (_, _) => Say("left", $"{row.Content}");
            rows.Children.Add(row);
            lines.Children.Add(new TextBlock { Text = $"Line {i}", Margin = new Thickness(10, 7, 10, 7) });
        }

        Clicked(new ToggleButton { Content = "Bold" }, 20, 490);
        var more = new Expander { Header = "More options", Content = new TextBlock { Text = "Nothing else" } };
        more.Expanding += (_, _) => Say("left", "More options");
        Place(more, 110, 482);
        var airplane = new ToggleSwitch { OnContent = "", OffContent = "" };
        AutomationProperties.SetName(airplane, "Airplane mode");
        airplane.Toggled += (_, _) => Say("left", "Airplane mode");
        Place(airplane, 420, 490);
    }

    void Say(string kind, string control) => Title = $"{++count} {kind} {control}";

    T Place<T>(T element, double x, double y, double width = 0, double height = 0) where T : FrameworkElement
    {
        Canvas.SetLeft(element, x);
        Canvas.SetTop(element, y);
        if (width > 0) (element.Width, element.Height) = (width, height);
        canvas.Children.Add(element);
        return element;
    }

    Button Button(string name, double x, double y, double width = 100, double height = 32)
    {
        var button = Place(new Button { Content = name }, x, y, width, height);
        button.Click += (_, _) => Say("left", name);
        return button;
    }

    void Clicked(ButtonBase button, double x, double y) =>
        Place(button, x, y).Click += (_, _) => Say("left", $"{button.Content}");

    /// For what is used by pressing it. Most controls keep the press to
    /// themselves, hence the last argument.
    T Said<T>(T element, string name) where T : UIElement
    {
        element.AddHandler(UIElement.PointerPressedEvent,
            new PointerEventHandler((_, _) => Say("left", name)), handledEventsToo: true);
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
        Place(new Border { Background = new SolidColorBrush(Colors.LightSteelBlue) }, x, y, width, height)
            .PointerPressed += (_, _) => Say("wrong", "Cover");

    StackPanel Panel(string name, double x)
    {
        var inside = new StackPanel();
        var panel = new ScrollViewer
        {
            Content = inside, BorderBrush = new SolidColorBrush(Colors.Gray), BorderThickness = new Thickness(1),
        };
        AutomationProperties.SetName(panel, name);
        Place(panel, x, 360, 320, 104).ViewChanged += (_, _) => Say("scroll", name);
        return inside;
    }

    void Menu(MenuBar menu, string name, params string[] items)
    {
        var top = Said(new MenuBarItem { Title = name }, name);
        foreach (var item in items)
        {
            var entry = new MenuFlyoutItem { Text = item };
            entry.Click += (_, _) => Say("left", item);
            top.Items.Add(entry);
        }
        menu.Items.Add(top);
    }
}
