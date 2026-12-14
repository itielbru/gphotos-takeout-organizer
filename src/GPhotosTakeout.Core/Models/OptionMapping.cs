namespace GPhotosTakeout.Core.Models;

/// <summary>Bidirectional mapping between UI option ComboBox indices and core option enums.</summary>
public static class OptionMapping
{
    public static OutputStructure ToOutputStructure(int index) => index switch
    {
        0 => OutputStructure.YearMonth,
        1 => OutputStructure.Albums,
        2 => OutputStructure.Flat,
        _ => OutputStructure.YearMonth,
    };

    public static int ToIndex(OutputStructure value) => value switch
    {
        OutputStructure.YearMonth => 0,
        OutputStructure.Albums => 1,
        OutputStructure.Flat => 2,
        _ => 0,
    };

    public static AlbumStrategy ToAlbumStrategy(int index) => index switch
    {
        0 => AlbumStrategy.Shortcut,
        1 => AlbumStrategy.Duplicate,
        2 => AlbumStrategy.JsonManifest,
        3 => AlbumStrategy.Nothing,
        _ => AlbumStrategy.Shortcut,
    };

    public static int ToIndex(AlbumStrategy value) => value switch
    {
        AlbumStrategy.Shortcut => 0,
        AlbumStrategy.Duplicate => 1,
        AlbumStrategy.JsonManifest => 2,
        AlbumStrategy.Nothing => 3,
        _ => 0,
    };

    public static DuplicateHandling ToDuplicateHandling(int index) => index switch
    {
        0 => DuplicateHandling.KeepBest,
        1 => DuplicateHandling.KeepAll,
        _ => DuplicateHandling.KeepBest,
    };

    public static int ToIndex(DuplicateHandling value) => value switch
    {
        DuplicateHandling.KeepBest => 0,
        DuplicateHandling.KeepAll => 1,
        _ => 0,
    };
}
