package dev.odest.remedia.download

import java.io.ByteArrayOutputStream
import java.io.DataOutputStream
import java.io.File
import java.io.IOException
import java.io.OutputStream
import java.io.RandomAccessFile
import java.nio.ByteBuffer

/** What a downloaded song's file says about itself, for the media scanner and other players. */
internal class SongTags(
    val title: String,
    val artist: String?,
    val album: String?,
    /** A JPEG or PNG cover, or null to leave the file without one. */
    val cover: ByteArray?,
)

/** Boxes that only hold other boxes, on the way down to a track's chunk offsets. */
private val CONTAINERS = setOf("moov", "trak", "mdia", "minf", "stbl", "moof", "traf")

/**
 * Copies the M4A file [source] to [out] with [tags] as its iTunes-style metadata, the "ilst" list
 * in the movie box's user data, which Android's media scanner reads. YouTube's files carry an
 * empty one, which is replaced.
 *
 * The movie box grows, so absolute file offsets behind it move: chunk offsets ("stco", "co64")
 * and explicit fragment base offsets ("tfhd") are shifted, and the optional fragment index
 * ("mfra"), only a seeking aid, is left out.
 */
internal fun writeTagged(source: File, out: OutputStream, tags: SongTags) {
    RandomAccessFile(source, "r").use { file ->
        val boxes = topLevelBoxes(file)
        val moov = boxes.singleOrNull { it.type == "moov" } ?: throw IOException("No movie box in $source")
        val oldMoov = file.read(moov)
        // Measures the shift with chunk offsets unchanged first, since patching them keeps the size.
        val shift = (rebuild(oldMoov, tags, shift = 0).size - oldMoov.size).toLong()
        val mediaAfterMoov = boxes.any { it.type == "mdat" && it.offset > moov.offset }
        val newMoov = rebuild(oldMoov, tags, shift = if (mediaAfterMoov) shift else 0L)

        val buffer = ByteArray(64 * 1024)
        for (box in boxes) {
            when {
                box.type == "moov" -> out.write(newMoov)
                box.type == "mfra" -> Unit
                box.type == "moof" && box.offset > moov.offset -> out.write(patchOffsets(file.read(box), shift))
                else -> {
                    file.seek(box.offset)
                    var left = box.size
                    while (left > 0) {
                        val read = file.read(buffer, 0, minOf(left, buffer.size.toLong()).toInt())
                        if (read < 0) throw IOException("$source ends inside its ${box.type} box")
                        out.write(buffer, 0, read)
                        left -= read
                    }
                }
            }
        }
    }
}

private class Box(val type: String, val offset: Long, val size: Long)

private fun topLevelBoxes(file: RandomAccessFile): List<Box> = buildList {
    var offset = 0L
    while (offset + 8 <= file.length()) {
        file.seek(offset)
        var size = file.readInt().toLong() and 0xffffffffL
        val type = ByteArray(4).also(file::readFully).toString(Charsets.ISO_8859_1)
        if (size == 1L) size = file.readLong()
        if (size == 0L) size = file.length() - offset
        if (size < 8 || offset + size > file.length()) throw IOException("Broken $type box at $offset")
        add(Box(type, offset, size))
        offset += size
    }
}

private fun RandomAccessFile.read(box: Box): ByteArray {
    if (box.size > Int.MAX_VALUE) throw IOException("${box.type} box too big")
    seek(box.offset)
    return ByteArray(box.size.toInt()).also(::readFully)
}

/** The movie box without its user data, its chunk offsets moved by [shift], then [tags]. */
private fun rebuild(moov: ByteArray, tags: SongTags, shift: Long): ByteArray {
    val children = children(moov)
        .filter { (type, _) -> type != "udta" }
        .map { (_, bytes) -> patchOffsets(bytes, shift) }
    return box("moov", *children.toTypedArray(), userData(tags))
}

/** The boxes inside [container], whose own 8-byte header comes first, as their types and bytes. */
private fun children(container: ByteArray): List<Pair<String, ByteArray>> = buildList {
    val buffer = ByteBuffer.wrap(container)
    var offset = 8
    while (offset + 8 <= container.size) {
        val size = buffer.getInt(offset)
        val type = String(container, offset + 4, 4, Charsets.ISO_8859_1)
        // 64-bit and to-the-end sizes don't occur inside these small boxes.
        if (size < 8 || offset + size > container.size) throw IOException("Broken $type box")
        add(type to container.copyOfRange(offset, offset + size))
        offset += size
    }
}

/** [box] with the absolute file offsets in it, at any depth, moved by [shift]. */
private fun patchOffsets(box: ByteArray, shift: Long): ByteArray {
    if (shift == 0L) return box
    val type = String(box, 4, 4, Charsets.ISO_8859_1)
    val buffer = ByteBuffer.wrap(box)
    when (type) {
        in CONTAINERS -> {
            val children = children(box).map { (_, bytes) -> patchOffsets(bytes, shift) }
            return box(type, *children.toTypedArray())
        }
        // Full box header, then the entry count and 32-bit offsets.
        "stco" -> for (i in 0 until buffer.getInt(12)) {
            val at = 16 + i * 4
            buffer.putInt(at, ((buffer.getInt(at).toLong() and 0xffffffffL) + shift).toInt())
        }
        "co64" -> for (i in 0 until buffer.getInt(12)) {
            val at = 16 + i * 8
            buffer.putLong(at, buffer.getLong(at) + shift)
        }
        // Full box header and track ID, then the base offset if the first flag says there is one.
        "tfhd" -> if (buffer.getInt(8) and 0x1 != 0) buffer.putLong(16, buffer.getLong(16) + shift)
    }
    return box
}

/** The user data box holding [tags], in the layout iTunes writes. */
private fun userData(tags: SongTags): ByteArray {
    val items = listOfNotNull(
        textItem("©nam", tags.title),
        tags.artist?.let { textItem("©ART", it) },
        tags.album?.let { textItem("©alb", it) },
        tags.cover?.let { cover ->
            val isPng = cover.size > 4 && cover[0] == 0x89.toByte() && cover[1] == 'P'.code.toByte()
            item("covr", dataType = if (isPng) 14 else 13, cover)
        },
    )
    val handler = box("hdlr", ByteArray(8), "mdirappl".toByteArray(Charsets.ISO_8859_1), ByteArray(9))
    val meta = box("meta", ByteArray(4), handler, box("ilst", *items.toTypedArray()))
    return box("udta", meta)
}

private fun textItem(type: String, value: String) = item(type, dataType = 1, value.toByteArray(Charsets.UTF_8))

/** A metadata item: its value in a "data" box with the value's type and no locale. */
private fun item(type: String, dataType: Int, value: ByteArray) =
    box(type, box("data", int(dataType), int(0), value))

private fun int(value: Int) = ByteBuffer.allocate(4).putInt(value).array()

private fun box(type: String, vararg parts: ByteArray): ByteArray {
    val bytes = ByteArrayOutputStream()
    DataOutputStream(bytes).run {
        writeInt(8 + parts.sumOf { it.size })
        write(type.toByteArray(Charsets.ISO_8859_1))
        parts.forEach(::write)
    }
    return bytes.toByteArray()
}
