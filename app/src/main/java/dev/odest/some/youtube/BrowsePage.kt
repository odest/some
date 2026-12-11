package dev.odest.some.youtube

import org.schabi.newpipe.extractor.InfoItem
import org.schabi.newpipe.extractor.Page

internal data class BrowsePage(val items: List<InfoItem>, val next: Page?)
