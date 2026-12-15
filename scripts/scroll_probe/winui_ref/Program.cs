using System;
using System.Diagnostics;
using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;
using Microsoft.UI.Xaml.Media;

// Prints `SCROLL <QPC seconds> <offset>` each frame the ScrollViewer's
// vertical offset changes, and `ready` once shown. Code only, with no
// App.xaml: the controls' XAML types come from their own metadata provider.
public class App : Application, IXamlMetadataProvider
{
    readonly Microsoft.UI.Xaml.XamlTypeInfo.XamlControlsXamlMetaDataProvider controls = new();
    public IXamlType GetXamlType(Type type) => controls.GetXamlType(type);
    public IXamlType GetXamlType(string fullName) => controls.GetXamlType(fullName);
    public XmlnsDefinition[] GetXmlnsDefinitions() => controls.GetXmlnsDefinitions();

    Window window;
    ScrollViewer scroll;
    double last = double.NaN;
    bool told;

    public App()
    {
        UnhandledException += (s, e) => Console.Error.WriteLine($"unhandled: {e.Exception}");
        // No XamlControlsResources: a ScrollViewer and TextBlocks take the
        // framework's own styles, and an unpackaged app without App.xaml
        // has no resources.pri for the controls' (0xC000027B at start).
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        var rows = new StackPanel();
        for (int i = 0; i < 400; i++)
        {
            rows.Children.Add(new Border
            {
                Height = 40,
                Background = new SolidColorBrush(i % 2 == 0 ? ColorHelper.FromArgb(255, 0x26, 0x2a, 0x33) : ColorHelper.FromArgb(255, 0x2e, 0x33, 0x3d)),
                Child = new TextBlock { Text = $"Row {i}", Foreground = new SolidColorBrush(Colors.White), Margin = new Thickness(12, 10, 0, 0) },
            });
        }
        scroll = new ScrollViewer { Content = rows };
        window = new Window { Title = "scroll-feel", Content = scroll };
        var argv = Environment.GetCommandLineArgs();
        int height = argv.Length > 1 && int.TryParse(argv[1], out var h) ? h : 500;
        window.AppWindow.Resize(new Windows.Graphics.SizeInt32(600, height));
        window.AppWindow.Move(new Windows.Graphics.PointInt32(0, 0));
        CompositionTarget.Rendering += (s, e) =>
        {
            if (!told && scroll.ViewportHeight > 0)
            {
                told = true;
                Console.WriteLine($"VIEWPORT {scroll.ViewportHeight:F1}");
            }
            var offset = scroll.VerticalOffset;
            if (offset != last)
            {
                last = offset;
                Console.WriteLine($"SCROLL {(double)Stopwatch.GetTimestamp() / Stopwatch.Frequency:F6} {offset:F3}");
            }
        };
        window.Activate();
        Console.WriteLine("ready");
    }

    [STAThread]
    static void Main(string[] args)
    {
        try
        {
            WinRT.ComWrappersSupport.InitializeComWrappers();
            Application.Start(p =>
            {
                var context = new Microsoft.UI.Dispatching.DispatcherQueueSynchronizationContext(
                    Microsoft.UI.Dispatching.DispatcherQueue.GetForCurrentThread());
                System.Threading.SynchronizationContext.SetSynchronizationContext(context);
                new App();
            });
        }
        catch (Exception e)
        {
            Console.Error.WriteLine($"failed: {e}");
            Environment.Exit(1);
        }
    }
}
