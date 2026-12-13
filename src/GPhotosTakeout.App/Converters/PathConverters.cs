using System;
using GPhotosTakeout.Core.IO;
using Microsoft.UI.Xaml.Data;

namespace GPhotosTakeout.App.Converters;

/// <summary>Folder part of a path, with separators isolated so Hebrew segments keep their order.</summary>
public sealed class PathFolderConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is string p ? PathDisplay.Isolate(PathDisplay.Split(p).Folder) : "";

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

/// <summary>File-name part of a path.</summary>
public sealed class PathFileNameConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is string p ? PathDisplay.Split(p).FileName : "";

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}
