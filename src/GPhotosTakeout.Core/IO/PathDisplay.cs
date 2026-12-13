namespace GPhotosTakeout.Core.IO;

/// <summary>
/// Display-only helpers for showing file paths in a right-to-left UI. A path is left-to-right data,
/// but a "\" between two Hebrew segments takes the right-to-left direction and swaps the segments.
/// These never change the real path: keep using the original for tooltips, copying and I/O.
/// </summary>
public static class PathDisplay
{
    /// <summary>Left-to-right mark.</summary>
    public const char Lrm = '‎';

    /// <summary>Wraps every path separator in LRMs so neighboring segments keep their order.</summary>
    public static string Isolate(string path)
    {
        ArgumentNullException.ThrowIfNull(path);
        return path
            .Replace("\\", $"{Lrm}\\{Lrm}", StringComparison.Ordinal)
            .Replace("/", $"{Lrm}/{Lrm}", StringComparison.Ordinal);
    }

    /// <summary>Splits at the last separator: folder without the trailing separator, and the file name.</summary>
    public static (string Folder, string FileName) Split(string path)
    {
        ArgumentNullException.ThrowIfNull(path);
        var i = path.LastIndexOfAny(['\\', '/']);
        return i < 0 ? ("", path) : (path[..i], path[(i + 1)..]);
    }
}
