import { AlbumPage } from "~/components/photo/AlbumPage";
import { getImages } from "~/lib/api/queries";

/** /studio/album/favorite */
export default function FavoriteAlbumPage() {
  return <AlbumPage album="favorite" />;
}
