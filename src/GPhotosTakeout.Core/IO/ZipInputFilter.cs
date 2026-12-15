using System.Security;

namespace GPhotosTakeout.Core.IO;

/// <summary>Result of splitting user-supplied paths into ZIPs and everything else.</summary>
public sealed record ZipSplit(IReadOnlyList<string> Zips, IReadOnlyList<string> Rejected);

/// <summary>Pure filter for files added through the UI (picker or drag and drop).</summary>
public static class ZipInputFilter
{
    private static readonly EnumerationOptions FolderScanOptions = new()
    {
        RecurseSubdirectories = true,
        IgnoreInaccessible = true,
        MatchCasing = MatchCasing.CaseInsensitive,
        AttributesToSkip = FileAttributes.ReparsePoint | FileAttributes.Hidden | FileAttributes.System,
    };

    /// <summary>Paths ending in ".zip" (any case) are kept; every other path is reported as rejected.</summary>
    public static ZipSplit Split(IEnumerable<string> paths)
    {
        ArgumentNullException.ThrowIfNull(paths);
        var zips = new List<string>();
        var rejected = new List<string>();
        foreach (var p in paths)
            (p.EndsWith(".zip", StringComparison.OrdinalIgnoreCase) ? zips : rejected).Add(p);
        return new ZipSplit(zips, rejected);
    }

    /// <summary>
    /// Expands dropped files and folders: recursively collects <c>*.zip</c> files from dropped folders
    /// (ignoring non-ZIP files inside folders, reporting empty or inaccessible folders as rejected),
    /// and filters directly dropped files the same way as <see cref="Split"/>.
    /// </summary>
    public static ZipSplit Expand(IEnumerable<string> paths)
    {
        ArgumentNullException.ThrowIfNull(paths);

        var comparer = OperatingSystem.IsWindows() ? StringComparer.OrdinalIgnoreCase : StringComparer.Ordinal;
        var seen = new HashSet<string>(comparer);
        var zips = new List<string>();
        var rejected = new List<string>();

        foreach (var p in paths)
        {
            if (string.IsNullOrWhiteSpace(p))
                continue;

            if (Directory.Exists(p))
            {
                try
                {
                    var found = Directory.EnumerateFiles(p, "*.zip", FolderScanOptions).ToList();
                    found.Sort(StringComparer.OrdinalIgnoreCase);

                    if (found.Count == 0)
                    {
                        rejected.Add(p);
                    }
                    else
                    {
                        foreach (var zip in found)
                        {
                            if (seen.Add(zip))
                                zips.Add(zip);
                        }
                    }
                }
                catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or SecurityException)
                {
                    rejected.Add(p);
                }
            }
            else if (p.EndsWith(".zip", StringComparison.OrdinalIgnoreCase))
            {
                if (seen.Add(p))
                    zips.Add(p);
            }
            else
            {
                rejected.Add(p);
            }
        }

        return new ZipSplit(zips, rejected);
    }

    /// <summary>Returns the file or folder name for display, stripping any trailing directory separator.</summary>
    public static string DisplayName(string path)
    {
        ArgumentNullException.ThrowIfNull(path);
        var trimmed = Path.TrimEndingDirectorySeparator(path);
        var name = Path.GetFileName(trimmed);
        return string.IsNullOrEmpty(name) ? trimmed : name;
    }
}
