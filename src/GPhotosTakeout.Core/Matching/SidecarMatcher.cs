using GPhotosTakeout.Core.Models;

namespace GPhotosTakeout.Core.Matching;

/// <summary>
/// Matches media files to their Google Photos JSON sidecars across all archives
/// and folders (a media file in "Album X" may have its sidecar in "Photos from 2023").
///
/// Strategy:
///   1. A sidecar in the media's own folder wins (same archive first).
///   2. A full filename match beats an extension-less one.
///   3. Another folder's sidecar is borrowed only when it is clear which photo it
///      describes: a wrong date is worse than none.
///   4. Media with no sidecar of its own (Motion/Live Photo videos, "-edited"
///      copies) resolve to the sidecar of the still or original they belong to.
/// </summary>
public sealed class SidecarMatcher
{
    // Extensions whose video half typically ships without its own JSON and should
    // inherit metadata from a sibling still image (Live/Motion Photos).
    private static readonly HashSet<string> SiblinglessVideoExtensions =
        new(StringComparer.OrdinalIgnoreCase) { ".mp", ".mv", ".mov", ".mp4" };

    /// <summary>
    /// Matches all media entries in the index. Sidecars themselves are excluded
    /// from the output; every non-sidecar entry yields exactly one MatchResult.
    /// </summary>
    public IReadOnlyList<MatchResult> Match(IEnumerable<TakeoutEntry> entries)
    {
        var all = entries.ToList();

        var index = new SidecarIndex(all);

        var media = all.Where(e => !e.IsSidecar).ToList();
        var results = new List<MatchResult>(media.Count);

        foreach (var m in media)
        {
            var sidecar = index.Find(m);
            results.Add(new MatchResult
            {
                Media = m,
                Sidecar = sidecar,
                Kind = sidecar is null ? MatchKind.Unmatched : ClassifyMatch(m, sidecar),
            });
        }

        return results;
    }

    private static MatchKind ClassifyMatch(TakeoutEntry media, TakeoutEntry sidecar)
    {
        var recovered = FilenameNormalizer.RecoverMediaNameFromSidecar(sidecar.FileName);
        if (FilenameNormalizer.ParseMediaName(media.FileName).Counter != 0)
        {
            // Compare against "A(1).jpg", not the sidecar's "A.jpg.supplemental-metadata(1)".
            var described = FilenameNormalizer.ParseSidecarName(sidecar.FileName);
            if (!SiblinglessVideoExtensions.Contains(Path.GetExtension(media.FileName)) ||
                described.Full == FilenameNormalizer.ParseMediaName(media.FileName).Full)
                return MatchKind.NormalizedVariant;
            recovered = described.Full;
        }
        if (string.Equals(recovered, media.FileName, StringComparison.OrdinalIgnoreCase))
            return MatchKind.Exact;

        // A video that resolved to a sidecar whose recovered name is a *different*
        // (still-image) file is the Motion/Live Photo case: inherited from a sibling.
        var mediaExt = Path.GetExtension(media.FileName);
        var sidecarMediaExt = Path.GetExtension(recovered);
        if (SiblinglessVideoExtensions.Contains(mediaExt) &&
            !mediaExt.Equals(sidecarMediaExt, StringComparison.OrdinalIgnoreCase))
            return MatchKind.SiblingInherited;

        var hadFullToken = sidecar.FileName.Contains(".supplemental-metadata.", StringComparison.OrdinalIgnoreCase);
        return hadFullToken ? MatchKind.TruncatedSupplemental : MatchKind.NormalizedVariant;
    }

    /// <summary>Lookup tables over one set of entries.</summary>
    private sealed class SidecarIndex
    {
        private readonly Dictionary<(string Name, int Counter), List<TakeoutEntry>> _byFullName = new();
        private readonly Dictionary<(string Name, int Counter), List<TakeoutEntry>> _byStem = new();

        // Sizes of the media with a given folder, full name and counter.
        private readonly Dictionary<(string Folder, string Name, int Counter), List<long>> _mediaLengths = new();

        public SidecarIndex(IEnumerable<TakeoutEntry> entries)
        {
            foreach (var entry in entries)
            {
                if (entry.IsSidecar)
                {
                    var name = FilenameNormalizer.ParseSidecarName(entry.FileName);
                    Add(_byFullName, (name.Full, name.Counter), entry);
                    Add(_byStem, (name.Stem, name.Counter), entry);
                }
                else
                {
                    var name = FilenameNormalizer.ParseMediaName(entry.FileName);
                    Add(_mediaLengths, (entry.Folder, name.Full, name.Counter), entry.Length);
                }
            }
        }

        public TakeoutEntry? Find(TakeoutEntry media)
        {
            var name = FilenameNormalizer.ParseMediaName(media.FileName);
            var folder = media.Folder;

            // An edited copy may carry its own counter, e.g. "IMG-edited(1).jpg".
            int[] counters = name.Edited && name.Counter != 0 ? [name.Counter, 0] : [name.Counter];

            foreach (var counter in counters)
            {
                var full = _byFullName.GetValueOrDefault((name.Full, counter));
                var stem = _byStem.GetValueOrDefault((name.Stem, counter));

                foreach (var candidates in new[] { full, stem })
                {
                    var local = candidates?.Find(c => c.ArchiveId == media.ArchiveId && c.Folder == folder)
                        ?? candidates?.Find(c => c.Folder == folder);
                    if (local is not null)
                        return local;
                }

                foreach (var candidates in new[] { full, stem })
                {
                    if (candidates is not null && Borrow(media, name.Full, counter, candidates) is { } found)
                        return found;
                }
            }

            return null;
        }

        private TakeoutEntry? Borrow(TakeoutEntry media, string fullName, int counter, List<TakeoutEntry> candidates)
        {
            var unverified = new List<TakeoutEntry>();
            foreach (var candidate in candidates)
            {
                if (!_mediaLengths.TryGetValue((candidate.Folder, fullName, counter), out var lengths))
                    unverified.Add(candidate);
                else if (lengths.Contains(media.Length))
                    return candidate; // Same name and size next to the sidecar: the same photo.
                // Otherwise a different photo lives next to this sidecar.
            }

            if (unverified.Count == 0)
                return null;
            var folder = unverified[0].Folder;
            return unverified.TrueForAll(c => c.Folder == folder) ? unverified[0] : null;
        }

        private static void Add<TKey, TValue>(Dictionary<TKey, List<TValue>> map, TKey key, TValue value)
            where TKey : notnull
        {
            if (!map.TryGetValue(key, out var list))
                map[key] = list = new List<TValue>();
            list.Add(value);
        }
    }
}
