import Head from "next/head";

import { SavedQuestionsSection } from "@/sections/SavedQuestionsSection";

export default function SavedPage() {
  return (
    <>
      <Head>
        <title>Saved questions · Self Study</title>
      </Head>
      <SavedQuestionsSection />
    </>
  );
}
