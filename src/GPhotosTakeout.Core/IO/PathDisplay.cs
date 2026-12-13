using System.Text;

namespace GPhotosTakeout.Core.IO;

/// <summary>
/// Display-only helpers for file paths shown in the UI.
/// </summary>
public static class PathDisplay
{
    private const char LeftToRightMark = '‎';

    /// <summary>
    /// Keeps the segments of a path that contains Hebrew/Arabic text in their real order.
    /// Without help, the Unicode bidi algorithm treats a backslash between two RTL segments
    /// as part of one RTL run and shows the segments in reverse order. A left-to-right mark
    /// after every separator makes the separator resolve to the surrounding LTR direction.
    /// The text itself is unchanged for the user; paths without RTL characters are returned as is.
    /// Use only for display, never for file system calls.
    /// </summary>
    public static string ForBidi(string? path)
    {
        if (string.IsNullOrEmpty(path) || !ContainsRtl(path))
            return path ?? "";

        var sb = new StringBuilder(path.Length + 8);
        foreach (var c in path)
        {
            sb.Append(c);
            if (c is '\\' or '/')
                sb.Append(LeftToRightMark);
        }
        return sb.ToString();
    }

    // Hebrew, Arabic, Syriac, Thaana, NKo blocks plus the Hebrew/Arabic presentation forms.
    private static bool ContainsRtl(string s)
    {
        foreach (var c in s)
        {
            if (c is >= '֐' and <= 'ࣿ' or >= 'יִ' and <= '﷿' or >= 'ﹰ' and <= '﻿')
                return true;
        }
        return false;
    }
}
