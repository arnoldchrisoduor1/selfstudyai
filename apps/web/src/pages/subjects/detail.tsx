import Head from "next/head";
import { useRouter } from "next/router";

import { ErrorState } from "@self-study/ui/ErrorState";
import { Loader } from "@self-study/ui/Loader";

import { SubjectWorkspaceSection } from "@/sections/SubjectWorkspaceSection";

export default function SubjectDetailPage() {
  const router = useRouter();
  const id = typeof router.query.id === "string" ? router.query.id : "";

  return (
    <>
      <Head>
        <title>Subject · Self Study</title>
      </Head>
      {!router.isReady ? <Loader label="Loading" /> : null}
      {router.isReady && !id ? (
        <ErrorState title="Missing subject" message="Open a subject from the subjects list." />
      ) : null}
      {router.isReady && id ? <SubjectWorkspaceSection subjectId={id} /> : null}
    </>
  );
}