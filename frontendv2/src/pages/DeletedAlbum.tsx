import { AlbumPage } from "~/components/photo/AlbumPage";
import { getImages } from "~/lib/api/queries";

/** /studio/album/deleted: soft-deleted images, with Restore instead of Delete. */
export default function DeletedAlbumPage() {
  return <AlbumPage album="deleted" />;
}
