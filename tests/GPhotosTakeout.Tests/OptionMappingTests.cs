using GPhotosTakeout.Core.Models;
using Xunit;

namespace GPhotosTakeout.Tests;

public class OptionMappingTests
{
    [Theory]
    [InlineData(0, OutputStructure.YearMonth)]
    [InlineData(1, OutputStructure.Albums)]
    [InlineData(2, OutputStructure.Flat)]
    public void OutputStructure_RoundTrips_ForAllValidValues(int index, OutputStructure expected)
    {
        Assert.Equal(expected, OptionMapping.ToOutputStructure(index));
        Assert.Equal(index, OptionMapping.ToIndex(expected));
    }

    [Theory]
    [InlineData(0, AlbumStrategy.Shortcut)]
    [InlineData(1, AlbumStrategy.Duplicate)]
    [InlineData(2, AlbumStrategy.JsonManifest)]
    [InlineData(3, AlbumStrategy.Nothing)]
    public void AlbumStrategy_RoundTrips_ForAllValidValues(int index, AlbumStrategy expected)
    {
        Assert.Equal(expected, OptionMapping.ToAlbumStrategy(index));
        Assert.Equal(index, OptionMapping.ToIndex(expected));
    }

    [Theory]
    [InlineData(0, DuplicateHandling.KeepBest)]
    [InlineData(1, DuplicateHandling.KeepAll)]
    public void DuplicateHandling_RoundTrips_ForAllValidValues(int index, DuplicateHandling expected)
    {
        Assert.Equal(expected, OptionMapping.ToDuplicateHandling(index));
        Assert.Equal(index, OptionMapping.ToIndex(expected));
    }

    [Theory]
    [InlineData(-1)]
    [InlineData(-100)]
    [InlineData(3)]
    [InlineData(int.MinValue)]
    [InlineData(int.MaxValue)]
    public void ToOutputStructure_OutOfRangeIndex_FallsBackToYearMonth(int index) =>
        Assert.Equal(OutputStructure.YearMonth, OptionMapping.ToOutputStructure(index));

    [Theory]
    [InlineData(-1)]
    [InlineData(-100)]
    [InlineData(4)]
    [InlineData(int.MinValue)]
    [InlineData(int.MaxValue)]
    public void ToAlbumStrategy_OutOfRangeIndex_FallsBackToShortcut(int index) =>
        Assert.Equal(AlbumStrategy.Shortcut, OptionMapping.ToAlbumStrategy(index));

    [Theory]
    [InlineData(-1)]
    [InlineData(-100)]
    [InlineData(2)]
    [InlineData(int.MinValue)]
    [InlineData(int.MaxValue)]
    public void ToDuplicateHandling_OutOfRangeIndex_FallsBackToKeepBest(int index) =>
        Assert.Equal(DuplicateHandling.KeepBest, OptionMapping.ToDuplicateHandling(index));

    [Theory]
    [InlineData((OutputStructure)(-1))]
    [InlineData((OutputStructure)3)]
    [InlineData((OutputStructure)99)]
    public void ToIndex_UndefinedOutputStructure_ReturnsZero(OutputStructure value) =>
        Assert.Equal(0, OptionMapping.ToIndex(value));

    [Theory]
    [InlineData((AlbumStrategy)(-1))]
    [InlineData((AlbumStrategy)4)]
    [InlineData((AlbumStrategy)99)]
    public void ToIndex_UndefinedAlbumStrategy_ReturnsZero(AlbumStrategy value) =>
        Assert.Equal(0, OptionMapping.ToIndex(value));

    [Theory]
    [InlineData((DuplicateHandling)(-1))]
    [InlineData((DuplicateHandling)2)]
    [InlineData((DuplicateHandling)42)]
    public void ToIndex_UndefinedDuplicateHandling_ReturnsZero(DuplicateHandling value) =>
        Assert.Equal(0, OptionMapping.ToIndex(value));

    [Fact]
    public void OutputStructure_ExhaustiveEnumValues_MapDistinctlyAndRoundTrip() =>
        AssertExhaustiveRoundTrip<OutputStructure>(OptionMapping.ToIndex, OptionMapping.ToOutputStructure);

    [Fact]
    public void AlbumStrategy_ExhaustiveEnumValues_MapDistinctlyAndRoundTrip() =>
        AssertExhaustiveRoundTrip<AlbumStrategy>(OptionMapping.ToIndex, OptionMapping.ToAlbumStrategy);

    [Fact]
    public void DuplicateHandling_ExhaustiveEnumValues_MapDistinctlyAndRoundTrip() =>
        AssertExhaustiveRoundTrip<DuplicateHandling>(OptionMapping.ToIndex, OptionMapping.ToDuplicateHandling);

    private static void AssertExhaustiveRoundTrip<TEnum>(
        Func<TEnum, int> toIndex,
        Func<int, TEnum> fromIndex)
        where TEnum : struct, Enum
    {
        var values = Enum.GetValues<TEnum>();
        var seenIndices = new HashSet<int>();

        foreach (var value in values)
        {
            var index = toIndex(value);
            Assert.True(index >= 0, $"Expected non-negative index for {typeof(TEnum).Name}.{value}, got {index}.");
            Assert.InRange(index, 0, values.Length - 1);
            Assert.True(seenIndices.Add(index), $"Duplicate index {index} for {typeof(TEnum).Name}.{value}.");
            Assert.Equal(value, fromIndex(index));
        }

        Assert.Equal(values.Length, seenIndices.Count);
    }
}
