using System;
using System.Diagnostics;
using System.Linq;
using GPhotosTakeout.App.Services;
using GPhotosTakeout.App.ViewModels;
using GPhotosTakeout.Core.IO;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.ApplicationModel.DataTransfer;
using Windows.Storage;

namespace GPhotosTakeout.App;

public sealed partial class MainWindow : Window
{
    private static readonly string[] CsvExt = [".csv"];
    private static readonly string[] JsonExt = [".json"];

    public MainViewModel Vm { get; }

    private readonly Microsoft.UI.Dispatching.DispatcherQueueTimer _focusTimer;

    public MainWindow()
    {
        InitializeComponent();
        Vm = new MainViewModel(DispatcherQueue, new SettingsService());
        Root.DataContext = Vm;

        // Mica flows through the entire window — no separate title bar at all.
        SystemBackdrop = new MicaBackdrop();
        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppHeader);

        // Keep header content from sliding under the caption buttons (min/max/close).
        Root.SizeChanged += (_, _) => UpdateHeaderInset();
        UpdateHeaderInset();

        _focusTimer = DispatcherQueue.CreateTimer();
        _focusTimer.Interval = TimeSpan.FromMilliseconds(200);
        _focusTimer.IsRepeating = false;
        _focusTimer.Tick += (_, _) => FocusCurrentStep();

        Vm.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(Vm.S))
                DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, RefreshOptionBoxes);
            else if (e.PropertyName == nameof(Vm.Step))
            {
                _focusTimer.Stop();
                _focusTimer.Start();
            }
        };
    }

    // The button that was just used (e.g. Continue) is collapsed with its step, and WinUI then
    // drops focus on the first control in the window (the language box). Move it to the first
    // control of the new step instead. This runs from a short timer: WinUI moves focus off the
    // collapsed button in a later pass, which overrides a merely queued Focus call (#86).
    private void FocusCurrentStep()
    {
        Control target = Vm.Step switch
        {
            WizardStep.Source => AddZipsButton,
            WizardStep.Options => StructureBox,
            WizardStep.Processing => StartButton,
            _ => OpenOutputButton,
        };
        // A collapsed step keeps its scroll offset, which can leave the focused control out of
        // view when the step is shown again (#86).
        var scroller = Vm.Step switch
        {
            WizardStep.Source => SourceScroller,
            WizardStep.Options => OptionsScroller,
            _ => null,
        };
        scroller?.ChangeView(null, 0, null, disableAnimation: true);
        target.Focus(FocusState.Programmatic);
    }

    // A closed ComboBox keeps a snapshot of its selected item's content, so after a runtime
    // language switch it still shows the old language. Re-selecting the same index (after the
    // item bindings have updated) refreshes it. Safe for the two-way index bindings: the index
    // is only persisted on language change and on Start, never on these intermediate values.
    private void RefreshOptionBoxes()
    {
        foreach (var box in new[] { StructureBox, AlbumBox, DuplicatesBox })
        {
            var index = box.SelectedIndex;
            box.SelectedIndex = -1;
            box.SelectedIndex = index;
        }
    }

    // Pushes the header content away from the caption buttons at the correct logical scale.
    private void UpdateHeaderInset()
    {
        if (AppHeader.XamlRoot is not { RasterizationScale: var scale and > 0 }) return;
        var rightLogical = AppWindow.TitleBar.RightInset / scale;
        AppHeader.Margin = new Thickness(0, 0, rightLogical, 0);
    }

    private void OnRemoveZip(object sender, RoutedEventArgs e)
    {
        if (sender is Button { Tag: string path })
            Vm.ZipFiles.Remove(path);
    }

    private async void OnAddZips(object sender, RoutedEventArgs e)
    {
        // Legacy WinRT FileOpenPicker crashes (0xc000027b) on multi-select (#99);
        // all pickers use the Windows App SDK picker instead.
        var picker = new Microsoft.Windows.Storage.Pickers.FileOpenPicker(AppWindow.Id);
        picker.FileTypeFilter.Add(".zip");
        picker.SuggestedStartLocation = Microsoft.Windows.Storage.Pickers.PickerLocationId.Downloads;

        var files = await picker.PickMultipleFilesAsync();
        if (files is { Count: > 0 })
            Vm.AddZips(files.Select(f => f.Path));
    }

    // The ZIP list is one Tab stop (arrow keys move between rows), so a row's remove button is
    // not always reachable with Tab. Delete on a focused row, or on its remove button, removes it.
    private void OnZipListKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key != Windows.System.VirtualKey.Delete)
            return;
        var path = e.OriginalSource switch
        {
            ListViewItem { Content: string p } => p,
            Button { Tag: string p } => p,
            _ => null,
        };
        if (path is null)
            return;
        Vm.ZipFiles.Remove(path);
        (sender as Control)?.Focus(FocusState.Keyboard);
        e.Handled = true;
    }

    private void OnRejectedFilesClosed(InfoBar sender, InfoBarClosedEventArgs args) => Vm.RejectedFilesText = null;

    private async void OnChooseOutput(object sender, RoutedEventArgs e)
    {
        var picker = new Microsoft.Windows.Storage.Pickers.FolderPicker(AppWindow.Id);
        picker.SuggestedStartLocation = Microsoft.Windows.Storage.Pickers.PickerLocationId.Desktop;

        var folder = await picker.PickSingleFolderAsync();
        if (folder is not null)
            Vm.SetOutput(folder.Path);
    }

    private void OnOpenOutput(object sender, RoutedEventArgs e)
    {
        if (string.IsNullOrWhiteSpace(Vm.OutputDirectory))
            return;
        try
        {
            Process.Start(new ProcessStartInfo
            {
                FileName = Vm.OutputDirectory,
                UseShellExecute = true,
            });
        }
        catch
        {
            // best effort
        }
    }

    private void OnOpenLog(object sender, RoutedEventArgs e)
    {
        if (string.IsNullOrWhiteSpace(Vm.LastLogPath))
            return;
        try
        {
            Process.Start(new ProcessStartInfo { FileName = Vm.LastLogPath, UseShellExecute = true });
        }
        catch
        {
            // best effort
        }
    }

    private void OnDragOver(object sender, DragEventArgs e)
    {
        if (e.DataView.Contains(StandardDataFormats.StorageItems))
        {
            e.AcceptedOperation = DataPackageOperation.Copy;
            e.DragUIOverride.Caption = Vm.S.AddZips;
        }
    }

    private async void OnDrop(object sender, DragEventArgs e)
    {
        if (!e.DataView.Contains(StandardDataFormats.StorageItems))
            return;

        string[] paths;
        var deferral = e.GetDeferral();
        try
        {
            var items = await e.DataView.GetStorageItemsAsync();
            paths = items
                .OfType<IStorageItem>()
                .Select(i => i.Path)
                .Where(p => !string.IsNullOrEmpty(p))
                .ToArray();
        }
        finally
        {
            deferral.Complete();
        }

        if (paths.Length == 0)
            return;

        var split = await Task.Run(() => ZipInputFilter.Expand(paths));
        Vm.ApplyZipSplit(split);
    }

    private void OnCopyErrors(object sender, RoutedEventArgs e)
    {
        if (Vm.ReportErrors.Count == 0)
            return;
        var pkg = new Windows.ApplicationModel.DataTransfer.DataPackage();
        pkg.SetText(string.Join(Environment.NewLine, Vm.ReportErrors));
        Windows.ApplicationModel.DataTransfer.Clipboard.SetContent(pkg);
    }

    private async void OnExportReport(object sender, RoutedEventArgs e)
    {
        var picker = new Microsoft.Windows.Storage.Pickers.FileSavePicker(AppWindow.Id);
        picker.SuggestedStartLocation = Microsoft.Windows.Storage.Pickers.PickerLocationId.Desktop;
        picker.SuggestedFileName = "gphotos-report";
        picker.FileTypeChoices.Add("CSV", CsvExt);
        picker.FileTypeChoices.Add("JSON", JsonExt);

        var file = await picker.PickSaveFileAsync();
        if (file is not null)
            await Vm.ExportReportAsync(file.Path);
    }
}
