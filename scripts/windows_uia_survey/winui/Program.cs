// WinUI 3's text fields, named as zgx's `atspi_text` example names its own:
// a heading, a TextBox, a multi-line TextBox and a PasswordBox, set up as
// the survey's WPF reference sets up WPF's. Built in code (no XAML): its
// texts are its arguments, the entry's and the text view's.
using System;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Markup;

namespace WinuiSurvey;

public static class Program
{
    [STAThread]
    public static void Main(string[] args)
    {
        WinRT.ComWrappersSupport.InitializeComWrappers();
        Application.Start(_ =>
        {
            var queue = Microsoft.UI.Dispatching.DispatcherQueue.GetForCurrentThread();
            System.Threading.SynchronizationContext.SetSynchronizationContext(
                new Microsoft.UI.Dispatching.DispatcherQueueSynchronizationContext(queue));
            new SurveyApp(args);
        });
    }
}

// An app with no XAML of its own gives XAML the controls' types itself.
public sealed class SurveyApp : Application, IXamlMetadataProvider
{
    readonly string[] texts;
    readonly Microsoft.UI.Xaml.XamlTypeInfo.XamlControlsXamlMetaDataProvider controls = new();
    Window window;

    public SurveyApp(string[] texts) => this.texts = texts;

    public IXamlType GetXamlType(Type type) => controls.GetXamlType(type);
    public IXamlType GetXamlType(string fullName) => controls.GetXamlType(fullName);
    public XmlnsDefinition[] GetXmlnsDefinitions() => controls.GetXmlnsDefinitions();

    protected override void OnLaunched(LaunchActivatedEventArgs e)
    {
        Resources.MergedDictionaries.Add(new XamlControlsResources());
        var panel = new StackPanel { Margin = new Thickness(16), Width = 460, HorizontalAlignment = HorizontalAlignment.Left };
        T Add<T>(T control, string name, double width) where T : FrameworkElement
        {
            if (name != null) AutomationProperties.SetName(control, name);
            if (width > 0) control.Width = width;
            control.HorizontalAlignment = HorizontalAlignment.Left;
            control.Margin = new Thickness(0, 0, 0, 8);
            panel.Children.Add(control);
            return control;
        }
        var heading = Add(new TextBlock { Text = "Survey", FontSize = 20 }, null, 0);
        AutomationProperties.SetHeadingLevel(heading, AutomationHeadingLevel.Level1);
        Add(new TextBox { Text = texts.Length > 0 ? texts[0] : "" }, "Survey entry", 420);
        Add(new TextBox
        {
            // Before its text: a box not yet taking Return keeps a text's
            // first line alone.
            AcceptsReturn = true,
            TextWrapping = TextWrapping.Wrap,
            Text = texts.Length > 1 ? texts[1] : "",
            Height = 96,
        }, "Survey text view", 420);
        Add(new PasswordBox { Password = "secret" }, "Survey password", 420);
        Add(new Button { Content = "Survey button" }, null, 140);
        window = new Window { Title = "WinUI text survey", Content = panel };
        window.AppWindow.Resize(new Windows.Graphics.SizeInt32(1040, 850));
        window.Activate();
    }
}
