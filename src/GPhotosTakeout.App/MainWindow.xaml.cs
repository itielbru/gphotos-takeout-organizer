using System;
using System.Diagnostics;
using System.Linq;
using GPhotosTakeout.App.Services;
using GPhotosTakeout.App.ViewModels;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Windows.ApplicationModel.DataTransfer;
using Windows.Storage;
using Windows.Storage.Pickers;
using WinRT.Interop;

namespace GPhotosTakeout.App;

public sealed partial class MainWindow : Window
{
    private static readonly string[] CsvExt = [".csv"];
    private static readonly string[] JsonExt = [".json"];

    public MainViewModel Vm { get; }

    public MainWindow()
    {
        InitializeComponent();
        Vm = new MainViewModel(DispatcherQueue, new SettingsService());
        Root.DataContext = Vm;
        Vm.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(MainViewModel.StepIndex))
                FocusStepEntryPoint();
        };

        // Mica flows through the entire window — no separate title bar at all.
        SystemBackdrop = new MicaBackdrop();
        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppHeader);

        // Keep header content from sliding under the caption buttons (min/max/close).
        Root.SizeChanged += (_, _) => UpdateHeaderInset();
        UpdateHeaderInset();

        Vm.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(Vm.S))
                DispatcherQueue.TryEnqueue(Microsoft.UI.Dispatching.DispatcherQueuePriority.Low, RefreshOptionBoxes);
        };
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

    // After a step change the control that had focus is collapsed and focus falls back to the first
    // focusable element, the language selector in the header (#86). Move it to the first control of
    // the new step instead. Queued so the new step is already visible and measured.
    private void FocusStepEntryPoint() =>
        DispatcherQueue.TryEnqueue(DispatcherQueuePriority.Low, () =>
        {
            Control? target = Vm.Step switch
            {
                WizardStep.Source => AddZipsButton,
                WizardStep.Options => StructureBox,
                WizardStep.Processing => StartButton,
                WizardStep.Summary => OpenOutputButton,
                _ => null,
            };
            target?.Focus(FocusState.Programmatic);
        });

    private nint Hwnd => WindowNative.GetWindowHandle(this);

    private void OnRemoveZip(object sender, RoutedEventArgs e)
    {
        if (sender is Button { Tag: string path })
            Vm.ZipFiles.Remove(path);
    }

    private async void OnAddZips(object sender, RoutedEventArgs e)
    {
        var picker = new FileOpenPicker();
        InitializeWithWindow.Initialize(picker, Hwnd);
        picker.FileTypeFilter.Add(".zip");
        picker.SuggestedStartLocation = PickerLocationId.Downloads;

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
        var picker = new FolderPicker();
        InitializeWithWindow.Initialize(picker, Hwnd);
        picker.FileTypeFilter.Add("*");
        picker.SuggestedStartLocation = PickerLocationId.Desktop;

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
        var deferral = e.GetDeferral();
        try
        {
            var items = await e.DataView.GetStorageItemsAsync();
            // Non-ZIP files are filtered (and reported) by the ViewModel.
            Vm.AddZips(items.OfType<StorageFile>().Select(f => f.Path));
        }
        finally
        {
            deferral.Complete();
        }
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
        var picker = new FileSavePicker();
        InitializeWithWindow.Initialize(picker, Hwnd);
        picker.SuggestedStartLocation = PickerLocationId.Desktop;
        picker.SuggestedFileName = "gphotos-report";
        picker.FileTypeChoices.Add("CSV", CsvExt);
        picker.FileTypeChoices.Add("JSON", JsonExt);

        var file = await picker.PickSaveFileAsync();
        if (file is not null)
            await Vm.ExportReportAsync(file.Path);
    }
}
