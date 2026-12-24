package dev.odest.some.youtube

/** One page of what a channel or playlist lists, and what asks for the next one, or null after the last. */
internal data class BrowsePage(val items: List<SearchItem>, val next: String?)
