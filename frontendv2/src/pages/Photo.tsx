import { AlbumPage } from "~/components/photo/AlbumPage";
import { getImages, getTrainingModels } from "~/lib/api/queries";

/** /studio/photo: the main album with the generation form. */
export default function PhotoPage() {
  return <AlbumPage album="all" />;
}
