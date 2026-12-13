using System;
using GPhotosTakeout.Core.IO;
using Microsoft.UI.Xaml.Data;

namespace GPhotosTakeout.App.Converters;

/// <summary>Display-only: keeps Hebrew path segments in their real order (see <see cref="PathDisplay.ForBidi"/>).</summary>
public sealed class PathDisplayConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        PathDisplay.ForBidi(value as string);

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}
